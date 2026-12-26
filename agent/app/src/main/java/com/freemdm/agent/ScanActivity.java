package com.freemdm.agent;

import android.Manifest;
import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.hardware.Camera;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.widget.FrameLayout;
import android.widget.Toast;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

import java.io.IOException;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Reads a QR code with the camera. Uses the old camera API because Android 4.4 has no other. */
@SuppressWarnings("deprecation")
public final class ScanActivity extends Activity implements SurfaceHolder.Callback, Camera.PreviewCallback {
    private final ExecutorService decoder = Executors.newSingleThreadExecutor();
    private FrameLayout root;
    private SurfaceView view;
    private Camera camera;
    private int cameraId;
    private volatile boolean busy;

    @Override
    protected void attachBaseContext(Context base) { super.attachBaseContext(Language.wrap(base)); }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        root = new FrameLayout(this);
        root.setBackgroundColor(0xFF000000);
        view = new SurfaceView(this);
        root.addView(view, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        setContentView(root);
        setTitle(R.string.scan);
        if (Build.VERSION.SDK_INT >= 23
                && checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[]{Manifest.permission.CAMERA}, 1);
        } else {
            view.getHolder().addCallback(this);
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        // An empty result means the request was interrupted, e.g. by a rotation.
        if (results.length == 0) return;
        if (results[0] == PackageManager.PERMISSION_GRANTED) recreate();
        else unavailable();
    }

    private void unavailable() {
        Toast.makeText(this, R.string.no_camera, Toast.LENGTH_LONG).show();
        finish();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        try {
            int count = Camera.getNumberOfCameras();
            Camera.CameraInfo info = new Camera.CameraInfo();
            cameraId = 0;
            for (int i = 0; i < count; i++) {
                Camera.getCameraInfo(i, info);
                if (info.facing == Camera.CameraInfo.CAMERA_FACING_BACK) {
                    cameraId = i;
                    break;
                }
            }
            if (count == 0) {
                unavailable();
                return;
            }
            camera = Camera.open(cameraId);
            Camera.Parameters p = camera.getParameters();
            Camera.Size best = null;
            for (Camera.Size s : p.getSupportedPreviewSizes()) {
                // Large enough for a dense code, small enough for a slow CPU.
                if (s.width > 1280) continue;
                if (best == null || s.width * s.height > best.width * best.height) best = s;
            }
            if (best != null) p.setPreviewSize(best.width, best.height);
            List<String> focus = p.getSupportedFocusModes();
            if (focus != null && focus.contains(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE)) {
                p.setFocusMode(Camera.Parameters.FOCUS_MODE_CONTINUOUS_PICTURE);
            }
            camera.setParameters(p);
            camera.setPreviewDisplay(holder);
            camera.setPreviewCallback(this);
        } catch (IOException | RuntimeException e) {
            release();
            unavailable();
        }
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        if (camera == null) return;
        try {
            camera.stopPreview();
            int rotation = rotation();
            camera.setDisplayOrientation(rotation);
            Camera.Size s = camera.getParameters().getPreviewSize();
            boolean upright = rotation % 180 != 0;
            int w = upright ? s.height : s.width;
            int h = upright ? s.width : s.height;
            float scale = Math.min((float) root.getWidth() / w, (float) root.getHeight() / h);
            int lw = Math.round(w * scale);
            int lh = Math.round(h * scale);
            if (lw > 0 && (Math.abs(lw - width) > 2 || Math.abs(lh - height) > 2)) {
                view.setLayoutParams(new FrameLayout.LayoutParams(lw, lh, Gravity.CENTER));
            }
            camera.setPreviewCallback(this);
            camera.startPreview();
        } catch (RuntimeException e) {
            unavailable();
        }
    }

    private int rotation() {
        Camera.CameraInfo info = new Camera.CameraInfo();
        Camera.getCameraInfo(cameraId, info);
        int degrees = 0;
        switch (getWindowManager().getDefaultDisplay().getRotation()) {
            case Surface.ROTATION_90: degrees = 90; break;
            case Surface.ROTATION_180: degrees = 180; break;
            case Surface.ROTATION_270: degrees = 270; break;
            default: break;
        }
        return info.facing == Camera.CameraInfo.CAMERA_FACING_FRONT
                ? (360 - (info.orientation + degrees) % 360) % 360
                : (info.orientation - degrees + 360) % 360;
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) { release(); }

    private void release() {
        if (camera == null) return;
        camera.setPreviewCallback(null);
        camera.release();
        camera = null;
    }

    @Override
    protected void onDestroy() {
        decoder.shutdownNow();
        super.onDestroy();
    }

    @Override
    public void onPreviewFrame(byte[] data, Camera cam) {
        if (busy || data == null || isFinishing()) return;
        busy = true;
        Camera.Size s = cam.getParameters().getPreviewSize();
        byte[] frame = data.clone();
        decoder.execute(() -> {
            try {
                // QR codes can be read in any rotation, so the frame needs no turning.
                String text = new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(
                        new PlanarYUVLuminanceSource(frame, s.width, s.height, 0, 0, s.width, s.height, false))))
                        .getText();
                runOnUiThread(() -> found(text));
            } catch (ReaderException | RuntimeException e) {
                busy = false;
            }
        });
    }

    private void found(String text) {
        if (isFinishing()) return;
        if (Store.Invite.parse(text) == null) {
            Toast.makeText(this, R.string.bad_qr, Toast.LENGTH_SHORT).show();
            view.postDelayed(() -> busy = false, 1500);
            return;
        }
        setResult(RESULT_OK, new Intent().putExtra("text", text));
        finish();
    }
}
