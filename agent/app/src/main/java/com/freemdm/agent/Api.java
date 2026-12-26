package com.freemdm.agent;

import android.app.admin.DevicePolicyManager;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.os.BatteryManager;
import android.os.Build;
import android.os.Environment;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.Charset;

import javax.net.ssl.HttpsURLConnection;

/** Talks to the FreeMDM server. All calls block and must run off the main thread. */
final class Api {
    /** The server answered with an error, as opposed to not being reachable. */
    static final class HttpException extends IOException {
        final int status;

        HttpException(int status, String message) {
            super(message);
            this.status = status;
        }
    }

    private static final Charset UTF8 = Charset.forName("UTF-8");
    private final Context context;
    private final Store store;

    Api(Context c) {
        context = c.getApplicationContext();
        store = new Store(c);
    }

    void enroll(Store.Invite invite) throws IOException {
        try {
            JSONObject body = new JSONObject()
                    .put("token", invite.token)
                    .put("hwid", store.hardwareId())
                    .put("info", info());
            JSONObject res = new JSONObject(
                    call(invite.server, null, "/api/device/enroll", body, 20000));
            store.enrolled(invite.server, res.getString("deviceToken"));
        } catch (JSONException e) {
            throw new IOException("unexpected answer from the server", e);
        }
    }

    void checkin() throws IOException {
        try {
            JSONArray packages = new JSONArray();
            for (PackageInfo p : context.getPackageManager().getInstalledPackages(0)) {
                int flags = p.applicationInfo == null ? 0 : p.applicationInfo.flags;
                boolean system = (flags & ApplicationInfo.FLAG_SYSTEM) != 0
                        && (flags & ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0;
                if (system) continue;
                packages.put(new JSONObject().put("package", p.packageName)
                        .put("versionCode", versionCode(p))
                        .put("versionName", p.versionName == null ? "" : p.versionName));
            }
            send("/api/device/checkin",
                    new JSONObject().put("info", info()).put("packages", packages));
        } catch (JSONException e) {
            throw new IOException(e);
        }
    }

    /** Returns {@code jobs} and, if the device should ask again with {@code resume}, {@code resync}. */
    JSONObject jobs(int wait, boolean resume) throws IOException {
        String res = call(store.server(), store.token(),
                "/api/device/jobs?wait=" + wait + "&resume=" + (resume ? 1 : 0), null, (wait + 25) * 1000);
        try {
            return new JSONObject(res);
        } catch (JSONException e) {
            throw new IOException("unexpected answer from the server", e);
        }
    }

    void status(long job, String status, String message) throws IOException {
        try {
            send("/api/device/jobs/" + job + "/status",
                    new JSONObject().put("status", status).put("message", message == null ? "" : message));
        } catch (JSONException e) {
            throw new IOException(e);
        }
    }

    /** Opens the APK from byte {@code from} on. The caller disconnects. */
    HttpURLConnection download(long versionId, long from) throws IOException {
        HttpURLConnection c = open(store.server(), store.token(), "/api/device/files/" + versionId, 30000);
        if (from > 0) c.setRequestProperty("Range", "bytes=" + from + "-");
        int code = c.getResponseCode();
        if (code != 200 && code != 206) {
            c.disconnect();
            throw new HttpException(code, "HTTP " + code);
        }
        return c;
    }

    private void send(String path, JSONObject body) throws IOException {
        call(store.server(), store.token(), path, body, 20000);
    }

    private static HttpURLConnection open(String server, String token, String path, int readTimeout)
            throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(server + path).openConnection();
        if (Build.VERSION.SDK_INT < 21 && c instanceof HttpsURLConnection) {
            ((HttpsURLConnection) c).setSSLSocketFactory(Tls12SocketFactory.get());
        }
        c.setConnectTimeout(10000);
        c.setReadTimeout(readTimeout);
        c.setUseCaches(false);
        c.setInstanceFollowRedirects(false);
        // Files must arrive byte for byte, and Content-Length must stay meaningful.
        c.setRequestProperty("Accept-Encoding", "identity");
        if (token != null) c.setRequestProperty("Authorization", "Bearer " + token);
        return c;
    }

    private static String call(String server, String token, String path, JSONObject body, int readTimeout)
            throws IOException {
        HttpURLConnection c = open(server, token, path, readTimeout);
        try {
            if (body != null) {
                byte[] bytes = body.toString().getBytes(UTF8);
                c.setRequestMethod("POST");
                c.setDoOutput(true);
                c.setFixedLengthStreamingMode(bytes.length);
                c.setRequestProperty("Content-Type", "application/json");
                try (OutputStream out = c.getOutputStream()) {
                    out.write(bytes);
                }
            }
            int code = c.getResponseCode();
            boolean ok = code >= 200 && code < 300;
            String text = read(ok ? c.getInputStream() : c.getErrorStream());
            if (ok) return text;
            String message = "HTTP " + code;
            try {
                message = new JSONObject(text).getString("message");
            } catch (JSONException ignored) {
                // Not our server's error format, e.g. a proxy page.
            }
            throw new HttpException(code, message);
        } finally {
            c.disconnect();
        }
    }

    private static String read(InputStream in) throws IOException {
        if (in == null) return "";
        try {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            for (int n; (n = in.read(buf)) > 0; ) out.write(buf, 0, n);
            return new String(out.toByteArray(), UTF8);
        } finally {
            in.close();
        }
    }

    private JSONObject info() throws JSONException {
        String agent = "";
        try {
            agent = context.getPackageManager().getPackageInfo(context.getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException ignored) {
            // Cannot happen for our own package.
        }
        Intent battery = context.registerReceiver(null, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        int level = battery == null ? -1 : battery.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
        int scale = battery == null ? 100 : battery.getIntExtra(BatteryManager.EXTRA_SCALE, 100);
        return new JSONObject()
                .put("manufacturer", Build.MANUFACTURER)
                .put("model", Build.MODEL)
                .put("android", Build.VERSION.RELEASE)
                .put("sdk", Build.VERSION.SDK_INT)
                .put("agentVersion", agent)
                .put("silent", silent(context))
                .put("freeBytes", Environment.getDataDirectory().getUsableSpace())
                .put("battery", level < 0 || scale <= 0 ? -1 : level * 100 / scale);
    }

    /** Device owners may install without asking since Android 6. */
    static boolean silent(Context c) {
        if (Build.VERSION.SDK_INT < 23) return false;
        DevicePolicyManager dpm = (DevicePolicyManager) c.getSystemService(Context.DEVICE_POLICY_SERVICE);
        return dpm != null && dpm.isDeviceOwnerApp(c.getPackageName());
    }

    @SuppressWarnings("deprecation")
    static long versionCode(PackageInfo p) {
        return Build.VERSION.SDK_INT >= 28 ? p.getLongVersionCode() : p.versionCode;
    }

    /** Installed versionCode, or -1. */
    static long installedVersion(Context c, String pkg) {
        try {
            return versionCode(c.getPackageManager().getPackageInfo(pkg, 0));
        } catch (PackageManager.NameNotFoundException e) {
            return -1;
        }
    }
}
