package com.freemdm.agent;

import android.annotation.SuppressLint;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.content.pm.ServiceInfo;
import android.content.res.Configuration;
import android.net.ConnectivityManager;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.IBinder;
import android.os.PowerManager;
import android.os.SystemClock;
import android.util.Log;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Keeps a request open to the server and carries out the jobs it returns.
 *
 * <p>The server is the only place that remembers jobs. After a restart or a lost connection the
 * service asks for all unfinished ones and compares them with what is installed, so nothing is
 * lost even when an update of the agent itself kills this process halfway.
 */
public final class AgentService extends Service {
    private static final String TAG = "FreeMDM";
    private static final int WAIT_SECONDS = 50;
    private static final long CHECKIN_MS = 10 * 60 * 1000;
    private static final int STATUS_ID = 1;
    private static final int INSTALL_ID_BASE = 1000;

    static volatile AgentService instance;
    static volatile boolean connected;
    /** Set while MainActivity is visible; called from any thread after a change. */
    static volatile Runnable listener;

    /** Newest last. Finished jobs stay for display until the service restarts. */
    private final List<Job> jobs = new ArrayList<>();
    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final Object sleeper = new Object();
    /** Resources in the language chosen in the app. */
    private volatile Context texts;
    private Thread poller;
    private Api api;
    private Store store;
    private volatile boolean running;
    private volatile boolean resume = true;
    private volatile long nextCheckin;

    private final BroadcastReceiver events = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (!ConnectivityManager.CONNECTIVITY_ACTION.equals(intent.getAction())) {
                nextCheckin = 0;
                recheck();
            }
            wake();
        }
    };

    static void start(Context c) {
        Store s = new Store(c);
        if (!s.enrolled() && s.pending() == null) return;
        Intent i = new Intent(c, AgentService.class);
        try {
            if (Build.VERSION.SDK_INT >= 26) c.startForegroundService(i);
            else c.startService(i);
        } catch (RuntimeException e) {
            // Android 12+ may refuse a start from the background; the next alarm tries again.
            Log.w(TAG, "cannot start the service now", e);
        }
    }

    @Override
    protected void attachBaseContext(Context base) {
        super.attachBaseContext(base);
        texts = Language.wrap(base);
    }

    /** Main thread: shows the notification and the channel names in the new language. */
    void languageChanged() {
        texts = Language.wrap(getBaseContext());
        createChannels();
        notifications().notify(STATUS_ID, statusNotification());
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        languageChanged();
    }

    @Override
    public IBinder onBind(Intent intent) { return null; }

    @Override
    @SuppressWarnings("deprecation")
    public void onCreate() {
        super.onCreate();
        instance = this;
        api = new Api(this);
        store = new Store(this);
        createChannels();
        if (Installer.hasSessions()) Installer.abandonAll(this);
        IntentFilter packages = new IntentFilter(Intent.ACTION_PACKAGE_ADDED);
        packages.addAction(Intent.ACTION_PACKAGE_REPLACED);
        packages.addAction(Intent.ACTION_PACKAGE_REMOVED);
        packages.addDataScheme("package");
        registerReceiver(events, packages);
        registerReceiver(events, new IntentFilter(ConnectivityManager.CONNECTIVITY_ACTION));
        scheduleAlarm();
        running = true;
        poller = new Thread(this::poll, "poll");
        poller.start();
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        Notification n = statusNotification();
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(STATUS_ID, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(STATUS_ID, n);
        }
        wake();
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        connected = false;
        instance = null;
        unregisterReceiver(events);
        poller.interrupt();
        worker.shutdownNow();
        changed();
        super.onDestroy();
    }

    List<Job> jobs() {
        synchronized (jobs) {
            return new ArrayList<>(jobs);
        }
    }

    /** The user wants an answer now: retry the connection and resend the device details. */
    void checkNow() {
        nextCheckin = 0;
        resume = true;
        wake();
    }

    // ---- connection ----

    private void poll() {
        long backoff = 5000;
        while (running) {
            try {
                if (!store.enrolled()) {
                    Store.Invite invite = Store.Invite.parse(store.pending());
                    if (invite == null) {
                        stopSelf();
                        return;
                    }
                    api.enroll(invite);
                }
                if (SystemClock.elapsedRealtime() >= nextCheckin) {
                    nextCheckin = SystemClock.elapsedRealtime() + CHECKIN_MS;
                    api.checkin();
                }
                boolean all = resume;
                resume = false;
                // The first request returns at once, so the screen shows the connection right away.
                JSONObject answer = api.jobs(connected && !all ? WAIT_SECONDS : 0, all);
                backoff = 5000;
                if (!connected) {
                    connected = true;
                    changed();
                }
                if (answer.optBoolean("resync")) resume = true;
                accept(answer.getJSONArray("jobs"), all);
            } catch (Api.HttpException e) {
                if (!running) return; // Replaced by a new enrollment; its token must stay.
                if (e.status == 401) {
                    Log.w(TAG, "the server removed this device");
                    store.removed();
                    stopSelf();
                    return;
                }
                if (!store.enrolled() && e.status == 403) store.pending(null);
                lost(e, backoff);
                backoff = Math.min(backoff * 2, 60000);
            } catch (IOException | JSONException | RuntimeException e) {
                lost(e, backoff);
                backoff = Math.min(backoff * 2, 60000);
            }
        }
    }

    private void lost(Exception e, long backoff) {
        if (!running) return;
        Log.i(TAG, "no connection: " + e);
        connected = false;
        resume = true;
        nextCheckin = 0;
        changed();
        synchronized (sleeper) {
            try {
                sleeper.wait(backoff);
            } catch (InterruptedException ignored) {
                // Stopping; the loop checks "running".
            }
        }
    }

    private void wake() {
        synchronized (sleeper) {
            sleeper.notifyAll();
        }
    }

    private void accept(JSONArray list, boolean all) throws JSONException {
        List<Job> fresh = new ArrayList<>();
        Set<Long> ids = new HashSet<>();
        synchronized (jobs) {
            for (int i = 0; i < list.length(); i++) {
                Job job = new Job(list.getJSONObject(i));
                ids.add(job.id);
                boolean known = false;
                for (int k = jobs.size() - 1; k >= 0; k--) {
                    Job old = jobs.get(k);
                    if (old.id == job.id && old.open()) known = true;
                    else if (old.pkg.equals(job.pkg)) forget(old);
                }
                if (!known) {
                    jobs.add(job);
                    fresh.add(job);
                }
            }
            if (all) {
                // A complete list: whatever is open here but not on the server was cancelled.
                for (Job old : new ArrayList<>(jobs)) if (old.open() && !ids.contains(old.id)) forget(old);
            }
        }
        if (all) worker.execute(this::cleanFiles);
        for (Job job : fresh) worker.execute(() -> run(job));
        if (!fresh.isEmpty()) changed();
    }

    private void forget(Job job) {
        synchronized (jobs) {
            jobs.remove(job);
        }
        notifications().cancel(INSTALL_ID_BASE + (int) job.id);
        changed();
    }

    private boolean isKnown(Job job) {
        synchronized (jobs) {
            return jobs.contains(job);
        }
    }

    // ---- jobs; everything below runs on the worker thread unless noted ----

    @SuppressLint("WakelockTimeout")
    @SuppressWarnings("deprecation")
    private void run(Job job) {
        PowerManager.WakeLock cpu = ((PowerManager) getSystemService(POWER_SERVICE))
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "freemdm:install");
        WifiManager wm = (WifiManager) getApplicationContext().getSystemService(WIFI_SERVICE);
        WifiManager.WifiLock wifi = wm == null ? null
                : wm.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "freemdm:download");
        cpu.acquire();
        if (wifi != null) wifi.acquire();
        try {
            if (!isKnown(job) || finishIfInstalled(job)) return;
            File apk = download(job);
            if (isKnown(job)) install(job, apk);
        } catch (JobFailed e) {
            fail(job, e.getMessage());
        } catch (Api.HttpException e) {
            // Usually 404/409: the job was cancelled or replaced on the server.
            Log.i(TAG, "job " + job.id + " dropped: " + e.getMessage());
            forget(job);
            if (e.status >= 500) resume = true;
        } catch (IOException e) {
            Log.i(TAG, "job " + job.id + " interrupted: " + e);
            forget(job);
            resume = true;
        } catch (RuntimeException e) {
            Log.e(TAG, "job " + job.id, e);
            fail(job, String.valueOf(e));
        } finally {
            if (wifi != null) wifi.release();
            cpu.release();
        }
    }

    private static final class JobFailed extends Exception {
        JobFailed(String message) { super(message); }
    }

    private boolean finishIfInstalled(Job job) throws JobFailed {
        long installed = Api.installedVersion(this, job.pkg);
        if (installed == job.versionCode) {
            succeed(job);
            return true;
        }
        if (installed > job.versionCode) {
            throw new JobFailed("a newer version is installed (versionCode " + installed + ")");
        }
        return false;
    }

    static File apkDir(Context c) {
        // Prefer the shared storage, because /data is tiny on many terminals. Needs no permission.
        File dir = c.getExternalFilesDir("apks");
        if (dir != null) return dir;
        dir = new File(c.getFilesDir(), "apks");
        dir.mkdirs();
        // The installer of Android 4.4 is another app and has to get at the file.
        dir.setExecutable(true, false);
        return dir;
    }

    private File apkDir() { return apkDir(this); }

    private File download(Job job) throws IOException, JobFailed {
        File done = new File(apkDir(), job.sha256 + ".apk");
        if (done.length() == job.size && job.sha256.equals(sha256(done))) return done;
        File part = new File(apkDir(), job.sha256 + ".part");
        long have = part.length();
        if (have > job.size) {
            part.delete();
            have = 0;
        }
        set(job, Job.State.DOWNLOADING);
        api.status(job.id, "downloading", "");
        if (apkDir().getUsableSpace() < job.size - have + 1024 * 1024) {
            throw new JobFailed("not enough storage to download " + job.size / 1024 / 1024 + " MB");
        }
        if (have < job.size) {
            HttpURLConnection c = api.download(job.versionId, have);
            try {
                if (c.getResponseCode() == 200) have = 0; // A proxy may ignore the range.
                try (InputStream in = c.getInputStream();
                     FileOutputStream out = new FileOutputStream(part, have > 0)) {
                    byte[] buf = new byte[65536];
                    for (int n; (n = in.read(buf)) > 0; ) {
                        out.write(buf, 0, n);
                        have += n;
                        int percent = (int) (have * 100 / Math.max(1, job.size));
                        if (percent != job.percent) {
                            job.percent = percent;
                            changed();
                            if (!isKnown(job)) throw new IOException("cancelled");
                        }
                    }
                    out.getFD().sync();
                }
            } finally {
                c.disconnect();
            }
        }
        if (part.length() < job.size) throw new IOException("the download ended early");
        if (!job.sha256.equals(sha256(part))) {
            part.delete();
            throw new JobFailed("the downloaded file is damaged");
        }
        if (!part.renameTo(done)) throw new JobFailed("cannot write to the storage");
        if (!Installer.hasSessions()) done.setReadable(true, false);
        return done;
    }

    private static String sha256(File f) throws IOException {
        try (InputStream in = new FileInputStream(f)) {
            MessageDigest d = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[65536];
            for (int n; (n = in.read(buf)) > 0; ) d.update(buf, 0, n);
            StringBuilder s = new StringBuilder();
            for (byte b : d.digest()) s.append(Character.forDigit(b >> 4 & 15, 16)).append(Character.forDigit(b & 15, 16));
            return s.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
    }

    private void install(Job job, File apk) throws IOException, JobFailed {
        if (!Installer.useSession(this)) {
            askUser(job, Installer.screen(this, apk), true);
            return;
        }
        set(job, Job.State.INSTALLING);
        api.status(job.id, "installing", "");
        try {
            Installer.commit(this, job, apk);
        } catch (IOException e) {
            // Local, not the network: typically no space left on /data.
            throw new JobFailed("cannot start the installation: " + e.getMessage());
        }
    }

    /** Main thread: Android finished a session or wants the user to confirm it. */
    void onInstallResult(long id, int status, String message, Intent confirm) {
        Job job = null;
        for (Job j : jobs()) if (j.id == id) job = j;
        if (job == null || !job.open()) return;
        final Job j = job;
        worker.execute(() -> {
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION && confirm != null) {
                askUser(j, confirm.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), true);
            } else if (status == PackageInstaller.STATUS_SUCCESS) {
                succeed(j);
            } else if (status == PackageInstaller.STATUS_FAILURE_ABORTED && !Api.silent(this)) {
                // The user said no. Keep the job and leave it to them to start it again.
                askUser(j, null, false);
            } else if (message != null && message.contains("Session relinquished") && !Api.silent(this)
                    && new File(apkDir(), j.sha256 + ".apk").exists()) {
                askUser(j, Installer.screen(this, new File(apkDir(), j.sha256 + ".apk")), true);
            } else {
                fail(j, message == null || message.isEmpty() ? "installation failed (" + status + ")" : message);
            }
        });
    }

    private void askUser(Job job, Intent confirm, boolean show) {
        job.confirm = confirm;
        set(job, Job.State.AWAITING_USER);
        report(job, "awaiting_user", "");
        if (!isKnown(job)) return;
        PendingIntent tap = PendingIntent.getActivity(this, (int) job.id,
                new Intent(this, MainActivity.class).putExtra("install", job.id)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_UPDATE_CURRENT | immutable());
        notifications().notify(INSTALL_ID_BASE + (int) job.id, builder("install")
                .setContentTitle(texts.getString(R.string.notif_install, job.name))
                .setContentText(texts.getString(R.string.notif_tap))
                .setContentIntent(tap)
                .setAutoCancel(true)
                .build());
        // Android 10+ only lets a visible app open screens; there the notification does it.
        if (show && (Build.VERSION.SDK_INT < 29 || listener != null)) openConfirm(job);
    }

    private void openConfirm(Job job) {
        Intent i = job.confirm;
        if (i == null) return;
        try {
            startActivity(i);
        } catch (RuntimeException e) {
            Log.w(TAG, "cannot open the installer", e);
        }
    }

    /** Main thread: the user tapped "Install" or the notification. */
    void userInstall(long id) {
        for (Job job : jobs()) {
            if (job.id != id || job.state != Job.State.AWAITING_USER) continue;
            if (job.confirm != null) {
                openConfirm(job);
            } else {
                set(job, Job.State.PENDING);
                worker.execute(() -> run(job));
            }
        }
    }

    /** Any thread: a package changed or the user came back; needed where Android reports nothing. */
    void recheck() {
        for (Job job : jobs()) {
            if (job.state == Job.State.AWAITING_USER
                    && Api.installedVersion(this, job.pkg) == job.versionCode) {
                worker.execute(() -> {
                    if (job.open()) succeed(job);
                });
            }
        }
    }

    private void succeed(Job job) {
        set(job, Job.State.INSTALLED);
        end(job, "installed", "");
    }

    private void fail(Job job, String message) {
        Log.w(TAG, "job " + job.id + " failed: " + message);
        job.error = message;
        set(job, Job.State.FAILED);
        end(job, "failed", message);
    }

    private void end(Job job, String status, String message) {
        job.confirm = null;
        notifications().cancel(INSTALL_ID_BASE + (int) job.id);
        new File(apkDir(), job.sha256 + ".apk").delete();
        new File(apkDir(), job.sha256 + ".part").delete();
        nextCheckin = 0;
        report(job, status, message);
        try {
            api.checkin();
        } catch (IOException ignored) {
            // The poll loop does it when the connection is back.
        }
    }

    /** Tells the server. Without a connection the job comes back later through "resume". */
    private void report(Job job, String status, String message) {
        try {
            api.status(job.id, status, message);
        } catch (Api.HttpException e) {
            if (job.open()) forget(job);
        } catch (IOException e) {
            resume = true;
        }
    }

    /** Deletes downloads that no open job needs. */
    private void cleanFiles() {
        File[] files = apkDir().listFiles();
        if (files == null) return;
        Set<String> keep = new HashSet<>();
        for (Job job : jobs()) {
            if (!job.open()) continue;
            keep.add(job.sha256 + ".apk");
            keep.add(job.sha256 + ".part");
        }
        for (File f : files) if (!keep.contains(f.getName())) f.delete();
    }

    private void set(Job job, Job.State state) {
        job.state = state;
        changed();
    }

    private static void changed() {
        Runnable l = listener;
        if (l != null) l.run();
    }

    // ---- Android plumbing ----

    private void scheduleAlarm() {
        AlarmManager am = (AlarmManager) getSystemService(ALARM_SERVICE);
        PendingIntent pi = PendingIntent.getBroadcast(this, 0, new Intent(this, StartReceiver.class),
                PendingIntent.FLAG_UPDATE_CURRENT | immutable());
        am.setInexactRepeating(AlarmManager.ELAPSED_REALTIME_WAKEUP,
                SystemClock.elapsedRealtime() + AlarmManager.INTERVAL_FIFTEEN_MINUTES,
                AlarmManager.INTERVAL_FIFTEEN_MINUTES, pi);
    }

    private static int immutable() {
        return Build.VERSION.SDK_INT >= 23 ? PendingIntent.FLAG_IMMUTABLE : 0;
    }

    private NotificationManager notifications() {
        return (NotificationManager) getSystemService(NOTIFICATION_SERVICE);
    }

    private void createChannels() {
        if (Build.VERSION.SDK_INT < 26) return;
        notifications().createNotificationChannel(new NotificationChannel(
                "status", texts.getString(R.string.channel_status), NotificationManager.IMPORTANCE_LOW));
        notifications().createNotificationChannel(new NotificationChannel(
                "install", texts.getString(R.string.channel_install), NotificationManager.IMPORTANCE_HIGH));
    }

    @SuppressWarnings("deprecation")
    private Notification.Builder builder(String channel) {
        Notification.Builder b = Build.VERSION.SDK_INT >= 26
                ? new Notification.Builder(this, channel) : new Notification.Builder(this);
        return b.setSmallIcon(R.drawable.ic_stat)
                .setPriority("install".equals(channel) ? Notification.PRIORITY_HIGH : Notification.PRIORITY_LOW);
    }

    private Notification statusNotification() {
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, MainActivity.class), immutable());
        return builder("status")
                .setContentTitle(texts.getString(R.string.app_name))
                .setContentText(texts.getString(R.string.notif_running))
                .setContentIntent(open)
                .setOngoing(true)
                .build();
    }
}
