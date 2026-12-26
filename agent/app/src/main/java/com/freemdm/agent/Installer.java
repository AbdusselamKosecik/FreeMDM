package com.freemdm.agent;

import android.annotation.TargetApi;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.net.Uri;
import android.os.Build;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Hands an APK to Android. */
final class Installer {
    private Installer() {}

    /** Android 4.4 has no PackageInstaller; its installer screen reads the file itself. */
    static boolean hasSessions() { return Build.VERSION.SDK_INT >= 21; }

    /**
     * Whether to install through our own session. Without device owner, Android 7 - 11 ask the user
     * either way, and a session there can fail with "Session relinquished" when its confirmation
     * is answered twice (seen on a Point Mobile PM67). The normal installer screen does not.
     */
    static boolean useSession(Context c) {
        int sdk = Build.VERSION.SDK_INT;
        return hasSessions() && (sdk < 24 || sdk >= 31 || Api.silent(c));
    }

    /** Opens Android's normal installer screen. It reports nothing back. */
    static Intent screen(Context c, File apk) {
        Uri uri = Build.VERSION.SDK_INT >= 24 ? ApkProvider.uri(c, apk) : Uri.fromFile(apk);
        return new Intent(Intent.ACTION_VIEW)
                .setDataAndType(uri, ApkProvider.TYPE)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_GRANT_READ_URI_PERMISSION);
    }

    /** Starts an install. The outcome, or a request for confirmation, arrives in InstallReceiver. */
    @TargetApi(21)
    static void commit(Context c, Job job, File apk) throws IOException {
        PackageInstaller installer = c.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(job.pkg);
        params.setSize(apk.length());
        if (Build.VERSION.SDK_INT >= 31) {
            // Lets Android 12+ skip the question when it updates an app that we installed.
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        int id = installer.createSession(params);
        PackageInstaller.Session session = null;
        try {
            session = installer.openSession(id);
            try (InputStream in = new FileInputStream(apk);
                 OutputStream out = session.openWrite("base.apk", 0, apk.length())) {
                byte[] buf = new byte[65536];
                for (int n; (n = in.read(buf)) > 0; ) out.write(buf, 0, n);
                session.fsync(out);
            }
            Intent result = new Intent(c, InstallReceiver.class).putExtra("job", job.id);
            // Android adds the result to the intent, so it has to be mutable.
            int flags = PendingIntent.FLAG_UPDATE_CURRENT
                    | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
            session.commit(PendingIntent.getBroadcast(c, id, result, flags).getIntentSender());
        } catch (IOException | RuntimeException e) {
            installer.abandonSession(id);
            throw e;
        } finally {
            if (session != null) session.close();
        }
    }

    /** Drops sessions left over from an earlier run; they occupy space on /data. */
    @TargetApi(21)
    static void abandonAll(Context c) {
        PackageInstaller installer = c.getPackageManager().getPackageInstaller();
        for (PackageInstaller.SessionInfo s : installer.getMySessions()) {
            try {
                installer.abandonSession(s.getSessionId());
            } catch (RuntimeException ignored) {
                // Already finished.
            }
        }
    }
}
