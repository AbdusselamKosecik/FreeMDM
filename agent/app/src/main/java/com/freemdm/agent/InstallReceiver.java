package com.freemdm.agent;

import android.annotation.TargetApi;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

/** Receives the outcome of a PackageInstaller session. */
@TargetApi(21)
public final class InstallReceiver extends BroadcastReceiver {
    @Override
    @SuppressWarnings("deprecation")
    public void onReceive(Context context, Intent intent) {
        AgentService service = AgentService.instance;
        // If the service restarted meanwhile, it asks the server again and checks what is installed.
        if (service == null) return;
        service.onInstallResult(
                intent.getLongExtra("job", -1),
                intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE),
                intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE),
                (Intent) intent.getParcelableExtra(Intent.EXTRA_INTENT));
    }
}
