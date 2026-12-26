package com.freemdm.agent;

import android.app.Activity;
import android.app.admin.DevicePolicyManager;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;

/** Answers the two questions the Android 12+ setup wizard asks a device owner. */
public final class ProvisionActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent result = new Intent();
        if (Build.VERSION.SDK_INT >= 29
                && DevicePolicyManager.ACTION_GET_PROVISIONING_MODE.equals(getIntent().getAction())) {
            result.putExtra(DevicePolicyManager.EXTRA_PROVISIONING_MODE,
                    DevicePolicyManager.PROVISIONING_MODE_FULLY_MANAGED_DEVICE);
        } else {
            AdminReceiver.provisioned(this, getIntent());
        }
        setResult(RESULT_OK, result);
        finish();
    }
}
