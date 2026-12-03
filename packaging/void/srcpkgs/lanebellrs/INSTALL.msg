To show the bell countdown in the XFCE panel:

  1. sudo xbps-install xfce4-genmon-plugin
  2. Right-click the panel > Panel > Add New Items > "Generic Monitor"
  3. Right-click the new item > Properties, then set:
       Command:  lanebellrs-genmon
       Label:    unchecked
       Period:   1
  Click the countdown to open the full schedule.

On GNOME, the applet starts at your next login (it needs the "AppIndicator
and KStatusNotifierItem Support" extension). Run `lanebellrs &` to start it now.
