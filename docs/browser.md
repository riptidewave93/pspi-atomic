# Browser

Internet > Browser in the launcher starts Firefox. Home closes it, and the next start opens the same tabs.

`/usr/libexec/pspi/browser` starts `pspi-osd web` and then Firefox in its place. `pspi-osd web` turns the gamepad into a mouse and draws the on-screen keyboard. It ends with Firefox, so none of these buttons do anything in games or in the launcher.

## Controls

| Button | Page | Keyboard open |
|---|---|---|
| D-pad | Moves the arrow, faster when held | Moves between keys |
| Stick | Moves the arrow | Moves the arrow, over the keyboard it picks keys |
| Cross | Left click, held is a right click, held while moving drags | Types the key, held types the other case. Clicks after the stick moved the arrow onto the page |
| Square | Right click | Deletes, held repeats |
| Triangle | Opens the keyboard | Space |
| Circle | Back, or closes the right click menu | Closes the keyboard |
| L and R | Scroll up and down | Shift and symbols |
| Start | Selects the address bar and opens the keyboard | Enter |
| Select | Full screen on and off | Full screen on and off |
| Home | Closes the browser | Closes the browser |

One press of Shift changes the next letter. Two quick presses turn on caps lock.

A click in a text box opens the keyboard. It lies over the page. If it would cover the box, the page shrinks instead and Firefox scrolls the box into view.

## How it works

* `osd/src/web.rs` reads the gamepad's event device, so it needs no change in the gamepad daemon. It drives labwc through the virtual pointer, virtual keyboard and input method protocols. The input method only tells it whether a text box has focus.
* `image/patches/labwc-cursor.patch` hides the arrow until a pointer moves, and again when the last pointer is gone. So no arrow shows at boot or in the launcher.
* `policies.json` in `/usr/lib64/firefox/distribution` turns off telemetry, studies, sponsored content and first run pages, and restores the last tabs.
* `pspi.js` turns off the Safe Mode question. Home during a slow start counts as a crash for Firefox, and three in a row would bring it up.
* The image adds Noto fonts for Chinese, Japanese, Korean, Arabic, Hebrew, Devanagari and Thai, a serif font and colour emoji.
