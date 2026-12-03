Lane Tech Bell Schedule for Void Linux
======================================

A countdown to the next bell at Lane Tech, right in your panel:
"P7 12:34" means 12 minutes left of 7th period, "→P8 02:30" means 8th
starts in two and a half minutes. Click it for the whole day's schedule.


INSTALL
-------
From inside this folder:

    sudo xbps-install --repository="$PWD" lanebellrs

xbps pulls in GTK4 and libadwaita from the normal Void mirrors if you
don't have them yet. This folder is a local repository, so it isn't signed
the way the official mirrors are. That's expected, and xbps won't ask
for a key.


SHOW IT IN THE XFCE PANEL
-------------------------
XFCE's tray only shows icons, so the countdown text comes from the
Generic Monitor plugin instead:

  1. sudo xbps-install xfce4-genmon-plugin
  2. Right-click the panel > Panel > Add New Items > "Generic Monitor"
  3. Right-click the new item > Properties, then set:
       Command:  lanebellrs-genmon
       Label:    unchecked
       Period:   1

Clicking the countdown opens the full schedule. You can also open it from
the app menu as "Lane Tech Bell Schedule".


SETTINGS
--------
~/.config/lanebellrs/config.toml (create it if it doesn't exist):

    show_period = true            # "P7 12:34" vs just "12:34"
    countdown_style = "full"      # or "minutes-until-warning": "13 min" until the last 5
    warn_minutes = 5              # bell icon starts ringing this many minutes out
    weekend_schedule = false      # count down on weekends too
    show_clock = false            # add a clock next to the countdown


UNINSTALL
---------
    sudo xbps-remove lanebellrs
