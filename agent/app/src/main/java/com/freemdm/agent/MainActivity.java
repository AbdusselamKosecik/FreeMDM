package com.freemdm.agent;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.Typeface;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.io.IOException;
import java.util.Arrays;
import java.util.List;

/** The only screen: connect by QR code, then show the connection and the jobs. */
public final class MainActivity extends Activity {
    private static final int SCAN = 1;
    private Store store;
    private LinearLayout content;
    private boolean enrolling;
    private boolean visible;
    private final Runnable refresh = this::render;

    @Override
    protected void attachBaseContext(Context base) { super.attachBaseContext(Language.wrap(base)); }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        store = new Store(this);
        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        content.setPadding(dp(16), dp(16), dp(16), dp(16));
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(content);
        setContentView(scroll);
        if (state == null) handle(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handle(intent);
    }

    private void handle(Intent intent) {
        long job = intent.getLongExtra("install", -1);
        if (job >= 0 && AgentService.instance != null) AgentService.instance.userInstall(job);
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            // Any web page can open this link, so always show which server it leads to.
            invite(intent.getDataString(), true);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        AgentService.listener = () -> {
            content.removeCallbacks(refresh);
            content.postDelayed(refresh, 100);
        };
        AgentService.start(this);
        if (AgentService.instance != null) AgentService.instance.recheck();
        render();
    }

    @Override
    protected void onPause() {
        visible = false;
        AgentService.listener = null;
        super.onPause();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request == SCAN && result == RESULT_OK) invite(data.getStringExtra("text"), store.enrolled());
    }

    private void invite(String text, boolean ask) {
        Store.Invite invite = Store.Invite.parse(text);
        if (invite == null) {
            Toast.makeText(this, R.string.bad_qr, Toast.LENGTH_LONG).show();
            return;
        }
        if (!ask) {
            enroll(invite);
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle(R.string.confirm_title)
                .setMessage(getString(R.string.confirm_text, invite.server))
                .setPositiveButton(R.string.ok, (d, w) -> enroll(invite))
                .setNegativeButton(R.string.cancel, null)
                .show();
    }

    private void enroll(Store.Invite invite) {
        if (enrolling) return;
        enrolling = true;
        render();
        Context app = getApplicationContext();
        new Thread(() -> {
            String error = null;
            try {
                new Api(app).enroll(invite);
            } catch (IOException | RuntimeException e) {
                error = e.getMessage() == null ? e.toString() : e.getMessage();
            }
            String message = error;
            runOnUiThread(() -> {
                enrolling = false;
                if (message != null) {
                    Toast.makeText(app, app.getString(R.string.enroll_failed, message), Toast.LENGTH_LONG).show();
                } else {
                    // Start clean: jobs of a previous server must not linger.
                    app.stopService(new Intent(app, AgentService.class));
                    AgentService.start(app);
                }
                render();
            });
        }).start();
    }

    // ---- screen ----

    private void render() {
        if (!visible) return;
        content.removeAllViews();
        if (enrolling) {
            text(getString(R.string.enrolling), 18, false);
        } else if (store.enrolled()) {
            renderStatus();
        } else {
            renderConnect();
        }
    }

    private void renderConnect() {
        content.setGravity(Gravity.CENTER);
        text(getString(store.wasRemoved() ? R.string.removed : R.string.intro), 18, false)
                .setTextAlignment(View.TEXT_ALIGNMENT_CENTER);
        button(R.string.scan, v -> startActivityForResult(new Intent(this, ScanActivity.class), SCAN));
        content.addView(scannerField());
        button(R.string.language, v -> chooseLanguage());
    }

    /** Barcode readers of handheld terminals type the code like a keyboard, often without Enter. */
    private EditText scannerField() {
        EditText field = new EditText(this);
        field.setHint(R.string.scan_hint);
        field.setGravity(Gravity.CENTER);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        Runnable done = () -> {
            String text = field.getText().toString();
            if (text.isEmpty()) return;
            field.getText().clear();
            invite(text, false);
        };
        field.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override public void afterTextChanged(Editable s) {
                field.removeCallbacks(done);
                // Wait until the reader stops typing.
                if (s.length() > 0 && Store.Invite.parse(s.toString()) != null) field.postDelayed(done, 700);
            }
        });
        field.setOnEditorActionListener((v, action, event) -> {
            field.removeCallbacks(done);
            done.run();
            return true;
        });
        field.requestFocus();
        return field;
    }

    private void renderStatus() {
        content.setGravity(Gravity.TOP);
        text(getString(AgentService.connected ? R.string.connected : R.string.disconnected), 20, true)
                .setTextColor(AgentService.connected ? 0xFF15803D : 0xFFB45309);
        text(store.server(), 14, false);
        boolean silent = Api.silent(this);
        text(getString(silent ? R.string.silent_on : R.string.silent_off), 14, false);
        renderPermissions(silent);

        AgentService service = AgentService.instance;
        List<Job> jobs = service == null ? java.util.Collections.<Job>emptyList() : service.jobs();
        if (jobs.isEmpty()) text(getString(R.string.no_jobs), 16, false);
        for (int i = jobs.size() - 1; i >= 0; i--) {
            Job job = jobs.get(i);
            text(job.name + " " + job.versionName, 18, true);
            text(describe(job), 14, false);
            if (job.state == Job.State.AWAITING_USER) button(R.string.install, v -> {
                if (AgentService.instance != null) AgentService.instance.userInstall(job.id);
            });
        }
        button(R.string.check_now, v -> {
            AgentService.start(this);
            if (AgentService.instance != null) AgentService.instance.checkNow();
        });
        button(R.string.reconnect, v -> startActivityForResult(new Intent(this, ScanActivity.class), SCAN));
        button(R.string.language, v -> chooseLanguage());
    }

    private void chooseLanguage() {
        String[] items = new String[Language.NAMES.length + 1];
        items[0] = getString(R.string.language_auto);
        System.arraycopy(Language.NAMES, 0, items, 1, Language.NAMES.length);
        int current = Arrays.asList(Language.CODES).indexOf(store.language()) + 1;
        new AlertDialog.Builder(this)
                .setTitle(R.string.language)
                .setSingleChoiceItems(items, current, (d, which) -> {
                    d.dismiss();
                    store.language(which == 0 ? null : Language.CODES[which - 1]);
                    if (AgentService.instance != null) AgentService.instance.languageChanged();
                    recreate();
                })
                .show();
    }

    private String describe(Job job) {
        switch (job.state) {
            case DOWNLOADING: return getString(R.string.st_downloading, job.percent);
            case AWAITING_USER: return getString(R.string.st_awaiting_user);
            case INSTALLING: return getString(R.string.st_installing);
            case INSTALLED: return getString(R.string.st_installed);
            case FAILED: return getString(R.string.st_failed, job.error);
            default: return getString(R.string.st_pending);
        }
    }

    /** Offers only what this Android version needs and does not have yet. */
    @SuppressLint("BatteryLife")
    @SuppressWarnings("deprecation")
    private void renderPermissions(boolean silent) {
        Uri self = Uri.parse("package:" + getPackageName());
        if (!silent) {
            if (Build.VERSION.SDK_INT >= 26) {
                if (!getPackageManager().canRequestPackageInstalls()) {
                    button(R.string.allow_sources, v -> open(
                            new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, self)));
                }
            } else if (Settings.Secure.getInt(getContentResolver(),
                    Settings.Secure.INSTALL_NON_MARKET_APPS, 0) == 0) {
                button(R.string.allow_sources, v -> open(new Intent(Settings.ACTION_SECURITY_SETTINGS)));
            }
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            button(R.string.allow_notifications, v -> {
                if (store.enrolled()) {
                    requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, 2);
                }
            });
        }
        if (Build.VERSION.SDK_INT >= 23 && !((PowerManager) getSystemService(POWER_SERVICE))
                .isIgnoringBatteryOptimizations(getPackageName())) {
            button(R.string.allow_battery, v -> open(
                    new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, self)));
        }
    }

    private void open(Intent intent) {
        try {
            startActivity(intent);
        } catch (RuntimeException e) {
            Toast.makeText(this, e.getMessage(), Toast.LENGTH_LONG).show();
        }
    }

    private TextView text(String s, int size, boolean bold) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        // Follows the language, also for Latin names in a right-to-left one.
        t.setTextAlignment(View.TEXT_ALIGNMENT_VIEW_START);
        if (bold) t.setTypeface(Typeface.DEFAULT_BOLD);
        t.setPadding(0, dp(bold ? 12 : 2), 0, dp(2));
        content.addView(t);
        return t;
    }

    private void button(int label, View.OnClickListener action) {
        Button b = new Button(this);
        b.setText(label);
        // Android capitalises with its own language, which turns the Turkish i into I.
        b.setAllCaps(false);
        b.setOnClickListener(action);
        content.addView(b, new LinearLayout.LayoutParams(-1, -2));
    }

    private int dp(int v) { return Math.round(v * getResources().getDisplayMetrics().density); }
}
