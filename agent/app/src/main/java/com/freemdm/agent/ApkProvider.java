package com.freemdm.agent;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;

import java.io.File;
import java.io.FileNotFoundException;

/** Lets Android's installer screen read a downloaded APK; Android 7+ refuses file:// addresses. */
public final class ApkProvider extends ContentProvider {
    static final String TYPE = "application/vnd.android.package-archive";

    static Uri uri(Context c, File apk) {
        return Uri.parse("content://" + c.getPackageName() + ".apks/" + apk.getName());
    }

    /** Downloads are named after their SHA-256; anything else is refused. */
    private File file(Uri uri) throws FileNotFoundException {
        String name = uri.getLastPathSegment();
        if (name == null || !name.matches("[0-9a-f]{64}\\.apk")) throw new FileNotFoundException();
        return new File(AgentService.apkDir(getContext()), name);
    }

    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        if (!"r".equals(mode)) throw new FileNotFoundException("read only");
        return ParcelFileDescriptor.open(file(uri), ParcelFileDescriptor.MODE_READ_ONLY);
    }

    @Override
    public Cursor query(Uri uri, String[] columns, String where, String[] args, String order) {
        MatrixCursor c = new MatrixCursor(new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE});
        try {
            File f = file(uri);
            c.addRow(new Object[]{f.getName(), f.length()});
        } catch (FileNotFoundException ignored) {
            // An empty result says the same.
        }
        return c;
    }

    @Override public boolean onCreate() { return true; }

    @Override public String getType(Uri uri) { return TYPE; }

    @Override public Uri insert(Uri uri, ContentValues values) { return null; }

    @Override public int delete(Uri uri, String where, String[] args) { return 0; }

    @Override public int update(Uri uri, ContentValues values, String where, String[] args) { return 0; }
}
