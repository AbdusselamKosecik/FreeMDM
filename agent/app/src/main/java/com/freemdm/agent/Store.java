package com.freemdm.agent;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Build;
import android.provider.Settings;

import java.util.UUID;

/** Settings kept on the device: the server address and this device's token. */
final class Store {
    static final String PREFS = "freemdm";
    private final SharedPreferences prefs;
    private final Context context;

    Store(Context c) {
        context = c.getApplicationContext();
        prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    String server() { return prefs.getString("server", null); }

    String token() { return prefs.getString("token", null); }

    boolean enrolled() { return token() != null; }

    void enrolled(String server, String token) {
        prefs.edit().putString("server", server).putString("token", token)
                .remove("pending").putBoolean("removed", false).commit();
    }

    /** The server no longer knows this device. */
    void removed() {
        prefs.edit().remove("token").putBoolean("removed", true).commit();
    }

    boolean wasRemoved() { return prefs.getBoolean("removed", false); }

    /** Code of the language chosen in the app, or null to follow Android. */
    String language() { return prefs.getString("language", null); }

    void language(String code) { prefs.edit().putString("language", code).commit(); }

    /** Enrollment address received from the setup wizard, used once there is a network. */
    String pending() { return prefs.getString("pending", null); }

    void pending(String url) { prefs.edit().putString("pending", url).commit(); }

    /** Identifies the hardware, so a device that enrolls again keeps its record. */
    @SuppressLint("HardwareIds")
    @SuppressWarnings("deprecation")
    String hardwareId() {
        String id = Settings.Secure.getString(context.getContentResolver(), Settings.Secure.ANDROID_ID);
        if (id == null || id.length() < 8) {
            id = prefs.getString("uuid", null);
            if (id == null) {
                id = UUID.randomUUID().toString();
                prefs.edit().putString("uuid", id).commit();
            }
        }
        // Terminals flashed from one image can share ANDROID_ID; the serial tells them apart.
        if (Build.VERSION.SDK_INT < 26 && !Build.UNKNOWN.equals(Build.SERIAL)) id += ":" + Build.SERIAL;
        return id;
    }

    /** What a QR code says: which server, and the token that allows enrolling. */
    static final class Invite {
        final String server;
        final String token;

        Invite(String server, String token) {
            this.server = server;
            this.token = token;
        }

        /**
         * Accepts {@code http(s)://server/enroll?t=TOKEN} and {@code freemdm://enroll?u=SERVER&t=TOKEN}.
         * Returns null for anything else.
         */
        static Invite parse(String text) {
            if (text == null) return null;
            Uri uri = Uri.parse(text.trim());
            if (uri.isOpaque() || uri.getScheme() == null) return null;
            String token = uri.getQueryParameter("t");
            String server;
            if ("freemdm".equalsIgnoreCase(uri.getScheme())) {
                server = uri.getQueryParameter("u");
            } else if (uri.getPath() != null && uri.getPath().endsWith("/enroll")) {
                String path = uri.getPath();
                server = uri.getScheme().toLowerCase(java.util.Locale.ROOT) + "://" + uri.getEncodedAuthority()
                        + path.substring(0, path.length() - "/enroll".length());
            } else {
                return null;
            }
            if (token == null || token.isEmpty() || server == null
                    || !(server.startsWith("http://") || server.startsWith("https://"))) return null;
            return new Invite(server, token);
        }
    }
}
