package com.freemdm.agent;

import android.content.Context;
import android.content.res.Configuration;

import java.util.Locale;

/** The language chosen in the app, for terminals whose Android does not offer the user's own. */
final class Language {
    /** Every language that has a values folder, in the order of the menu, with its own name. */
    static final String[] CODES = {"tr", "en", "de", "fr", "it", "bg", "az", "hy", "ka", "ar", "ur"};
    static final String[] NAMES = {"Türkçe", "English", "Deutsch", "Français", "Italiano", "Български",
            "Azərbaycanca", "Հայերեն", "ქართული", "العربية", "اردو"};

    private Language() {}

    /** Wraps the base context of a screen or service; without a choice Android's language applies. */
    static Context wrap(Context base) {
        // Not through Store: the application context does not exist yet here.
        String code = base.getSharedPreferences(Store.PREFS, Context.MODE_PRIVATE).getString("language", null);
        if (code == null) return base;
        Configuration c = new Configuration(base.getResources().getConfiguration());
        c.setLocale(new Locale(code));
        return base.createConfigurationContext(c);
    }
}
