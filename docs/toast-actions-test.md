# Notification and screenshot checks

## Screenshot editor

- The screenshot button always invokes Windows screen capture, not Zalo's
  screenshot shortcut. Windows' own completion toast retains its native editor action.

- Reproduced the old file-activation failure on Snipping Tool 11.2610.26.0:
  `0x80270254` (the app does not support the requested contract).
- Replaced the primary route with the Snipping Tool annotation protocol and a
  shared file token. Keep `isTemporary=false`; the stash image must not be deleted.
- Tested using generated PNGs, including a filename with spaces and Vietnamese
  characters. Windows UI Automation confirmed the annotation canvas, crop button
  and save button were present and enabled.
- No Paint or default-editor fallback. If both Snipping Tool routes fail, report
  failure and leave the screenshot preview available.

## Notifications

- Protocol links keep their existing route.
- Desktop foreground notifications can invoke the registered native toast COM
  callback with the original XML `launch` arguments. Arguments are not executed
  as a shell command.
- Do not delete the Windows record before reading its activation data.
- If the native callback is unavailable or fails, open the sender app and retain
  the Windows notification.
- Zalo on the test machine did not expose a registered toast callback during the
  check. No live Zalo notification was available. Opening its exact conversation
  is therefore **not verified**; a new notification is needed for an end-to-end test.
- After the user reported a fresh Zalo notification, a read-only check still found
  no Zalo record in Windows' notification database. This confirms that this
  particular report cannot be tested through the Windows toast database.
- Legacy tray balloons were previously shown only temporarily and never added to
  Smooth's notification history. They are now retained in memory (up to 100), survive
  Windows snapshots, and use `NIN_BALLOONUSERCLICK` for the latest notification
  from a still-registered tray icon. Older balloon records only open the app,
  since the legacy protocol cannot identify a particular historical message.
- A custom popup drawn entirely by Zalo, with no Windows toast or tray balloon,
  still cannot appear in this history automatically. Do not claim to have captured
  such a popup without observing the corresponding event.
- Live follow-up: identified a visible 352×82 popup owned by the Zalo process
  (`Chrome_WidgetWin_1`), clicked it, and confirmed that the foreground chat header
  matched the sender shown in the popup. Native Zalo popup activation works.
  This is distinct from activating a notification inside Smooth. The custom popup
  is not captured into Smooth's history by the Windows-toast or tray-balloon paths.

## Capture target visibility

- Hovering over screenshot actions does not replace a soft popup with a tooltip
  or schedule that popup to close.
- Starting capture does not explicitly close Smooth's current panel or restore
  focus to the previous application.
- Native Windows/app popups may still dismiss themselves when an external capture
  overlay takes focus. This change does not override another application's focus
  policy.
