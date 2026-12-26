package com.freemdm.agent;

import android.content.Intent;

import org.json.JSONException;
import org.json.JSONObject;

/** One "install this version" request from the server. */
final class Job {
    enum State {PENDING, DOWNLOADING, AWAITING_USER, INSTALLING, INSTALLED, FAILED}

    final long id;
    final String pkg;
    final String name;
    final long versionCode;
    final String versionName;
    final long versionId;
    final long size;
    final String sha256;

    volatile State state = State.PENDING;
    volatile int percent;
    volatile String error = "";
    /** Confirmation screen offered by Android, valid until it is answered. */
    volatile Intent confirm;

    Job(JSONObject o) throws JSONException {
        id = o.getLong("id");
        pkg = o.getString("package");
        name = o.getString("appName");
        versionCode = o.getLong("versionCode");
        versionName = o.getString("versionName");
        versionId = o.getLong("versionId");
        size = o.getLong("size");
        sha256 = o.getString("sha256");
    }

    boolean open() { return state != State.INSTALLED && state != State.FAILED; }
}
