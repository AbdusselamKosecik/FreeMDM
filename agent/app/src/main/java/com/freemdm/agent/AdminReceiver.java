package com.freemdm.agent;

import android.app.admin.DeviceAdminReceiver;
import android.app.admin.DevicePolicyManager;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.PersistableBundle;

/** Makes the agent eligible as device owner, which is what allows silent installs. */
public final class AdminReceiver extends DeviceAdminReceiver {
    @Override
    public void onProfileProvisioningComplete(Context context, Intent intent) {
        provisioned(context, intent);
    }

    /** Remembers the enrollment address that the setup QR code carried. */
    @SuppressWarnings("deprecation")
    static void provisioned(Context context, Intent intent) {
        if (Build.VERSION.SDK_INT < 21) return;
        PersistableBundle extras =
                intent.getParcelableExtra(DevicePolicyManager.EXTRA_PROVISIONING_ADMIN_EXTRAS_BUNDLE);
        String url = extras == null ? null : extras.getString("url");
        if (url != null && !new Store(context).enrolled()) new Store(context).pending(url);
        AgentService.start(context);
    }
}
