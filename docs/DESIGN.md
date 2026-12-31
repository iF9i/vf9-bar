# How BirdBar works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Supported systems

Setup accepts x64 Windows 10 version 2004 (build 19041) through 22H2 (19045), and Windows 11.
The following differences matter on Windows 10.

- Win+A opens Quick Settings when BirdBar handles the Windows key. The bell there opens Windows Action Center.
  Turn off **Windows key** to give Win+A back to Windows.
- Start imports the XML from `Export-StartLayout`. App IDs and shortcuts go into the same list as the
  JSON pins on Windows 11. Groups and folders become individual pins. Secondary tiles are skipped.
- Explorer keeps the current virtual desktop under `SessionInfo\<session>\VirtualDesktops`.
  The desktop list and names stay under `Explorer\VirtualDesktops`. BirdBar watches both locations.
- The volume and brightness window has a `NativeHWNDHost` with a `DirectUIHWND` child.
  BirdBar checks the shell process and waits for a matching change before hiding it. The window keeps its own opacity.
- System text uses Segoe UI when the variable faces are missing. Segoe MDL2 Assets stands in for Segoe Fluent Icons.
  Hibernate uses a clock, memory a chip and pins a diagonal thumbtack. Accessibility is drawn directly. Disk alerts open Disk Management.
- Live glass uses the fallback described under Glass. Explorer tray behaviour, notification banners, OCR without a
  package identity and hardware drivers still need checks on both endpoint builds.

On both systems, Windows can ask for radio or notification access on the UI thread while a worker waits for the answer.
If Windows refuses a radio change, BirdBar opens the corresponding Settings page.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through. It is as deep as the bar, and
  covers the screen only while something is open or moving, so that programs that let you pick a window find yours;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without its window changing size on the
way: it has the whole screen before the first frame and until the last. With *Floating panels* enabled, the same pair draws the panel
separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

The screen selection in `bar.screens` is `all`, `main` or `others`. Differences between displays live in `bar.displays`, keyed by
device path (`util::monitor_names`). Reading older settings converts `all_screens` and the per-screen table that used to be
called `screens`. If every connected display is switched off, the first eligible one keeps its bar.

With *Other screens*, Windows keeps the main taskbar, shortcuts and tray. BirdBar's icon there opens Settings even when
the last external display is unplugged. Its menu also checks for updates and quits. Before hiding secondary taskbars,
`taskbar::others` saves the old value, including the absence of a value, in `taskbar-others.txt`. Recovery restores it.

Joined islands keep the position of the first part. They move together between zones and stack along an upright edge.
Each screen omits the parts it hides. Pointing at a group, Batteries or a meter previews the panel beside the bar. Dropping a
compatible island on the middle of another joins them. The menu can also join, remove a part or split the group.

*Keep open* leaves the panel in its own slot on that screen. A pin that took an island's place keeps that place and the
others open beside the bar. A message from the pill can appear beyond a pinned panel. Drag a pin by its heading or empty space with a mouse or finger.
Its island comes out from under it and returns to the bar (`Surface::split`), and the panel makes up for the way to the pointer on a spring
(`Glass::catch_up`). Put back or unpinned, it goes into its island the same way (`merge`).
*Hide the island of a pinned panel* is on by default (`State::island_away`): an island whose panel is somewhere else is left out, and the
panel turns back into it. The clock island opens several panels and stays. The pill comes out for what its panel does not show.
Panels that float leave the bar as it is.
The panel follows the pointer in the units of each connected screen. A screen without a bar hosts pins in a temporary overlay with no edge strip or reserved space. Pins there stay within Windows’ work area as the taskbar moves. The last pin to leave releases the overlay after the drag ends. On release it
snaps to margins, the middle or nearby pins unless Alt is down. A double click on the heading restores the usual position.
Click the heading to focus the pin. Ctrl+Shift+arrow moves it 16 units. Right-click the heading or press the menu key to
move it to the next screen, put it back or unpin it.

*Bring pinned panels back* is on by default under Bar. `panels.json` keeps the page, the stable display key and, for a
detached pin, distances from its two nearest edges. A missing screen keeps its pins until it returns. Restoring a pin
does not request keyboard focus or start online lookups. Normal background updates continue.
The open panel, visible pins and the parts shown on each screen determine which sensors, devices and AI accounts need readings.
A full-screen window covers pins until it leaves. A field in a pin can take the keyboard without unpinning it.

With *Dim over windows*, islands over the active window fade. The input region keeps only the parts beside that window,
including the strip along the edge. A double click brings the bar back until the pointer leaves it.

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency). Before version 2004 of
Windows 10 there is no *live*, and the wallpaper stands in. From there to Windows 11 it needs a call without documentation
(`util::see_behind`).

With `State::saving` (by default in a remote session, with only basic graphics, or when Windows saves energy), the wallpaper takes the place of live glass, the springs are
the calm ones, and nothing moves without end: no sound wave, no title that scrolls by. The Background row explains why. Display and power changes restore the saved style when possible.

In a contrast theme (`State::contrast`) every colour is one of the theme, the glass is solid and has no shadow, and `Palette::edge` is set:
`Ui::plate` and `Ui::chosen` draw an outline then, where a faint fill would not be seen.

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

Windows draws a live backdrop again only where something in front of it changes. After a panel has closed, the islands could stay grey until the
pointer passed over them, so they get a veil too faint to see for a moment (`Glass::freshen`).

Panel headings, controls and cards use the text sizes and radii in `shell/ui.rs`. In Settings the rows of a section share a card.
A long label wraps beside its control. The same measurements set the height of the list and place the rows. Find a setting
checks both languages (the one on screen and English), including the page, section and choice labels. Clock and status
and Pill have their own pages and reset keys. Islands lists each part of a joined group and marks the parts that do not fit.
AI usage starts with Claude, ChatGPT Codex and Antigravity. More sources groups the extra ways to read limits, including T3 Code, Orca and custom files.

Before the first answer, the view draws the shapes of the rows and tells screen readers that it is loading.
`parts::Shimmer` sweeps light over their mask in reading order. The shapes stay still with reduced motion, power saving
or a contrast theme. Empty answers end the wait. Automatic Wi-Fi scans leave the refresh button alone.

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

A folder in Start has its own sheet. It grows from the icon's position in the scrolled grid with the panel spring and
returns to it with the retreat spring. The sheet stops taking clicks as soon as it starts to close. Reopening the same
folder during that movement reuses the sheet and reverses the springs and fades.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is. Before it leaves, the bar lifts a little, most where the pointer was. That is
  only the speed it sets out with, so it is gone as soon as without.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, or `look.animations` says so, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows, and so is a shortcut to one.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages. What the user keeps is written by
one thread, in order (`Writer` in `core/store.rs`), and the program waits for it only at its end.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

The key above Tab is known by its place, because what it types depends on the keyboard. With Alt it goes through the windows of the app in
front, but only when that is switched on: Japanese input methods and some editors use this shortcut.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out when Win goes down in a game, and outside of one once Windows
has refused a key, until it takes one again. Not at every press: other programs see that key too, and Telegram lost the next letter over it. If it
fails, Windows never hears that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only
Win on its own and Alt+Tab are taken, everything else stays with Windows. A Store app in full screen, or a small one kept on top, gives way to nobody but Windows,
so there Alt+Tab is left to it, too.

The hook hears nothing at all while a program that runs as administrator is in front, and some games have the same effect. There Windows opens its own
Start, whatever we do. But it also tells everybody which window comes to the front. When that is its Start, and the key is ours, theirs is closed with the
command its button has, and ours opens (`shell/start.rs`). While theirs is open, Windows gives the keyboard to nobody else, so it has to go first. If
ours was open already, the key was meant to close it, and it stays closed. Win+E and the like, and Alt+Tab, are left to Windows there.

Who wants the Start menu of Windows can have it. Then the hook leaves Win alone and Ctrl+Esc to Windows, nothing is closed any more, and our button
presses Ctrl+Esc: a hidden taskbar may not listen to its own command.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business, such as a program that sets the volume by itself.

The keys for the brightness never reach a program at all, and by the time Windows tells of a change its bubble has been seen. So
`platform/indicator.rs` keeps that window transparent for as long as the pill does the talking. When it opens and the brightness changes at the
same moment, it is closed and the pill speaks; otherwise it is about something else, such as flight mode, and can be seen 150 ms later. A
brightness that changes by itself has no window, and nothing is said. The guard and `--restore` make the window visible again.

## Fingers

A finger arrives as pointer messages and never becomes a mouse: a mouse would stay where the finger was lifted, light things up and open
previews there. What it wants is decided once, in `core/finger.rs`: a tap is a click, resting is the right button, sideways on the bar or on
a slider drags, up and down scrolls. A list that was pushed goes on with a spring whose stiffness follows from its speed and from how far it may
go, so it neither jerks when the finger lifts nor runs over the end. Pens still arrive as the mouse.

What would leave with the pointer, such as a bar called from the edge, stays four seconds after a finger was there.

Tapping a field calls the keyboard of Windows. Where it covers the bottom of a screen, that screen is that much lower until the field is left, so
the bar and its panels move above it. In other programs Windows shows that keyboard by itself, and has no public way to ask for it there.

## The language of the keyboard

Windows has one for every thread, so the label tells about the thread that is typed into (`platform/keyboard.rs`). That is not always the
one the window belongs to: an app from the Store sits in a frame of somebody else, and a console says it belongs to the program in it. For
the console, the window of its input method knows better.

No message tells other programs of a change. The hook gives a hint after the keys that may have made one, the shell hook of Windows sends
`HSHELL_LANGUAGE`, and another window in front is a reason too. Each time a thread of its own looks twice, 60 and 240 ms later. How an input
method writes (あ or A) has to be asked of the other window; that waits 100 ms at most, and only happens for languages that have such a thing.

## Batteries of devices

Windows keeps the battery of each headset or Bluetooth battery service as a property of a driver device. Reading it asks nothing
of the device itself. `core/bluetooth.rs` matches these levels to paired devices by container ID, with an unambiguous name as
a fallback. Audio endpoints still decide whether a headset is connected.

For Logitech devices on a receiver or cable, BirdBar uses HID++ (`core/hidpp.rs`). It asks for a name, kind, a number that tells the device
from others, and the level. Each question has a mark of ours, so G HUB can ask at the same time. The first look finds out who is there and how each
tells its level; after that it is two questions: the level, and whether it is still the same device. A device that does not answer is asleep and keeps the level it told last.
What there is to know about the questions came from [Solaar](https://github.com/pwr-Solaar/Solaar),
[OpenLogi](https://github.com/AprilNEA/OpenLogi) and [BatteryHub](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor), and so did the voltages of the batteries.

`core/batteries.rs` combines the two sources for Quick settings, the three rings by the clock, the Batteries island and low-battery alerts.
The receiver can serve several devices. Its unit IDs also match a mouse on its cable. Hiding a device hides its level and alerts while
leaving paired audio controls available. The island shows the lowest level, up to three devices, or only low ones.

The Bluetooth list refreshes every ten seconds. Other open battery views refresh every 15 seconds, the island every two minutes and
the rings or alerts alone every ten minutes. A device arriving or leaving prompts another look. With no audience, during a game or with
the screen off the timer and watchers stop. The HID handles close after each reading.

## Sticks and disks

`platform/drives.rs` lists what can be pulled out: what Windows calls removable and has a medium in it, and fixed disks on USB or FireWire, but never the
one Windows runs from. It is read when a letter comes or goes and when the quick settings open; no rights are needed. Ejecting asks the device
manager of Windows for the whole device with all its letters. A card in a reader is locked and dismounted instead, or the reader would be gone with it.
Windows refuses while a file is open, and the pill passes that on.

## Music in the pill

Pointing at the music brings its keys, 140 ms later, so that a pointer passing by changes nothing. The pill keeps the width it had (`state::Keys`)
until the pointer leaves, also when the next song has another title. Otherwise the keys and the neighbours would run away from the pointer.

The words of a song (`core/lyrics.rs`) are off until somebody wants them. Then lrclib.net is asked once for each song, a little after it has begun,
and what it says stays in memory. Only a recording of the same length is taken, or the words would come at the wrong time. A timer waits for the next
line, and only while it can be seen. All lines share one width in the pill.

Home and the standalone player use the same music card. Its slider and mute button control the Windows audio session.
The wheel over the card adjusts the player, using Spotify's own volume when available and its Windows audio session otherwise.
The dots select a player. Lyrics and Playlists share the space below the card.

Playlists are on by default when Spotify's desktop tool is installed. BirdBar asks the running app through `spotify_cli` without
a separate sign-in or Premium. The list opens from the card or from Home while nothing plays. Search filters the current folder,
playlist or queue. The list follows Spotify, sorts by name or remembers a local order for each folder. Each playlist remembers
which end to start from. The worker fetches covers near the visible songs and ignores replies for a place the user has left.
Home and the player size short lists to their contents. They share one Spotify session and request covers for both visible parts of the list, even on different screens.
Playback tries the queue first so Spotify can continue the playlist.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things, or for fewer or more if somebody wants that; what
is kept for good does not count. What is to be forgotten after some days goes with the minute of the clock, so nothing runs for it.

The list and its pictures are sealed with the key Windows keeps for the user (`platform/vault.rs`), so another account, or a disk in another
computer, shows nothing. It does not help against programs of the same user. What older versions wrote is read as it is. A picture that another
program is to see, because it is dragged out, opened, drawn on or shown in its folder, becomes an ordinary file before that and stays one: nobody
knows how long the other program comes back to it. A list that cannot be opened is put aside as `stash.bad`.

Text that looks like an access key, a token or a private key is not remembered (`core/secrets.rs`). The patterns are few and strict: a commit, an address
or a page about passwords has to stay. The text in a picture is read by Windows on this computer (`platform/ocr.rs`), and QR codes are made by
`core/qr.rs`, at the lowest level of correction and up to 858 bytes: more would be too fine for the camera of a phone.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A browser drags a picture as names and contents of files that do not exist yet, next to its address as text; mail programs do the same with
attachments. Whatever has the name of a picture is read when it is let go (`shell/drop.rs`), up to 64 MB, because the other program takes it back right after.
It then is a picture like one that was copied. If it cannot be read, its address is kept.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

A download is complete when a browser gives the file its real name, after one such as `.crdownload` or `.part`. While the switch for it is on, a
thread sleeps until a name in that folder changes (`platform/downloads.rs`); it never looks by itself. A click opens the file, but one that would
start something is only shown in its folder.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and makes its windows entirely see-through, which
   lets the mouse through as well. While the file exists there is something to put back. To Windows they stay windows that are shown: without
   one, programs that change the keyboard layout stop working. A property on each window says what was done and what it was like before.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   During the first minute the guard checks both the bar and Explorer. After 20 seconds without a reply it closes the bar and suspends
   autostart until a manual start succeeds. `start.txt` records an unfinished start and whether autostart needs restoring.
   Recovery keeps the saved state until Explorer reports the original auto-hide flag and its taskbars are opaque again.
   Recovery also restores the secondary taskbar setting if BirdBar left `taskbar-others.txt`.
   If Explorer is down at that moment, the guard keeps trying for ten minutes. After a crash it starts BirdBar again, but not when it
   crashed within a minute, and not after the third crash in a row with less than an hour between them. Then the taskbar stays with Windows.
3. If both die, the next start (or `birdbar --restore`) finds the file.
4. The release does not go back up the stack after a panic, because the code for that made up a third of the program. A thread of ours ends where it
   stands, so one feature stops and the rest goes on; each thread needs a name for that. After a panic on the main one the files are still written and
   the taskbar is given back, then the program ends and the guard does its part (`panicked` in `shell/main.rs`).
5. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again. It is told to hide itself only if it does not already:
   being told makes Explorer arrange its taskbars anew, and it may show one of them again over that.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. How high that is depends on the distance from the
edge, which one can choose; the windows hear of a new one only when the slider is at rest. A bar that hides by itself reserves nothing.
Explorer does not always say so when it drops the strip, so the look every two seconds (see *Hiding*) compares the work area too, and asks for
a new strip up to five times in a row.

Windows takes what is maximised along to the new room, but not every time: we have seen it leave all of them where they were, with a gap at the
edge or under the bar. So once the room has changed, on the way out, too, and by the guard after a crash, whatever has not followed is moved by
as much as each side of the room has (`layout::follow_room`). Only a window that filled the old room exactly is touched, and none that is full
screen.

A bar can lie on one strip of glass from side to side, always or while a window fills the screen. The strip is exactly as high as what is
reserved, so no line of the desktop shows between it and a maximised window. The islands on it give up glass, shadow and rim of their own
(`Glass::bare`) and move to the middle of the strip; a panel that grows out of one has them back while it is open. Next to something full screen
there is no strip, and without the setting it is not even built.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

Windows asks every shell hook where a window goes when it is minimised (`HSHELL_GETMINRECT`) and waits only a moment for the answer. The
main thread may be waiting for the next frame then, so the hook has a thread of its own (`win::listener`). It knows where the icons on the bar
rest and passes everything else on. The animation is still the one of Windows.

## The profiles of a browser

A window can have an app id of its own. Browsers give the windows of every profile but the first the id of the browser and something after a
dot, and next to it the name, the picture and the command of the profile (`RelaunchCommand` and its siblings among the properties of the
window). `wins::profile` reads those, and such a window goes to a button of its own. One that is pinned or hidden is kept in `bar.profiles`,
as nobody can be asked while it has no window. Screen time counts for the browser.

## Windows that are left out

A program can take its window off the taskbar with `ITaskbarList::DeleteTab`, which also puts the property `ITaskList_Deleted` on it. Explorer
goes by a list of its own that nobody can read, so the two may disagree. `wins.rs` says why a window should be left out, and `shown` in
`core/tasks.rs` decides: it stays out unless its app is in `always_show`. The same goes for windows that let clicks through. Tool windows and
windows that belong to another one are never offered.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- A pill that comes out alone takes the middle of the screen itself, or the end of the bar it is at, and slides to its place in the row if the
  rest of the bar follows.
- Told to show nothing at rest, the pill is not in the row at all (`State::pill_away`). It comes over the edge like one that comes out alone,
  once its neighbours have begun to make room, and a panel that grows out of it brings it back for as long as it is open.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
  The thin line that can be left in its place keeps the window there, though never next to something full screen.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away. At the top and at the right, the thread leaves out the corner with the buttons of a
  window.
- If it is told to, it also comes out while a program wants the user (`State::alerts`, the same that turns the line amber), and stays until that is over.
  Not over something that is full screen, and not while nothing is to disturb.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view. On the screens a game leaves free the bar still takes clicks.
- In Xbox mode every screen counts as covered by a game, and the bar reserves no space. Windows says when that mode begins and ends.
- Pointing at “Show desktop” shows the desktop by the same effect of Windows as the preview of a window, if peeking is on.
- “Show desktop” puts the desktop in front of a program in full screen without minimising it. What is behind the desktop covers nothing.
- The window of a screenshot tool lies over everything, the bar too, and the taskbar would not show it. The bar stays where it is below it, instead of
  leaving and coming back for every screenshot.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, BirdBar listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest,
  or every 30 seconds while the screen is off or locked.

## Rows

The bar has three rows of islands: one in the middle of the screen, and one at each end (`bar.order`, `bar.left`, `bar.right`; an island is in
one of them at most). `core/layout.rs` places them.

- The middle row is centred, whatever is at the ends. It steps aside only when one of them needs the room, and they never lie on each other.
- When there is not enough room, the apps take fewer places first, down to four. Then islands go: those that are read before those that are clicked, and
  of these the one furthest from the pill. The pill, the apps and the clock always stay.
- A panel that grows out of an island at an end opens towards the middle, and moves only those it touches.
- A dragged island goes to the place that would be closest to where it is held (`drop_at`). That is worked out from the pointer alone, not from what the
  bar looks like in the meantime, or a wide island would jump to and fro.
- Out in a corner of the screen a click means the island next to it.

## An upright bar

At the left or the right edge the bar is as narrow as it is high elsewhere, and its rows stand below each other. There is one translator for this,
`Edge` with its `Seat` in `core/layout.rs`: a place is so far along the edge, so long, so far from it and so deep. Everything about the bar is said in
these words and turned into `x` and `y` at the end, so there is one bar and not four. Another edge begins all windows anew (`App::start_over`).

- Text is never turned. `Flow` in `views/bar.rs` puts the parts of an island next to each other or below each other, and where that is not enough
  the upright form stands next to the lying one. Meters are always compact there, and names next to icons are left out.
- The pill has a short form in the column. When it has something to tell it lies down into the screen, in the form it has everywhere, over the
  windows (`State::pill_lies`), and none of its neighbours moves. What lasts, such as music or a timer, lies there for 3.5 seconds when it is new and
  while the pointer is on it. Where a panel is open, the short form has to do.
- The column cannot grow into a panel, so all panels open beside it. They unfold from their island and go back into it.

## From right to left

The default typefaces are BlackBird Sans and BlackBird Display. DirectWrite reads them from memory, so Windows needs no font installation.
The typeface picker lists these alongside installed families. Arabic letters keep their natural spacing. The Appearance page also picks
one of six logos for the interface and the Start shortcut belonging to this copy.

A language that is read from right to left (`@direction = rtl`) turns the whole layout around, and there is no switch for it. The views know
nothing of this. They count from the left as ever, and two places mirror what they do:

- The painter mirrors the place of everything it draws (`Painter::at`), and gives each text its direction: one with Arabic or Hebrew letters is
  read from right to left, any other from left to right, and names inside of it are the work of DirectWrite.
- `Ui::done` mirrors the record of the view once: what can be clicked, dragged, scrolled and typed into. From there on, everything is where it is
  seen, for the pointer, the focus, the animations and the readers of the screen.

What belongs to the layout goes with it: sliders fill up from the right, the scroll mark is on the left, a curve has its newest value on the
left, menus open to the left of the pointer, and the arrows that point back and on are changed for each other. What means the same everywhere stays:
pictures, rings, clock times, QR codes, the digits of a code, the keys of a player and how far a song is. A view keeps such a thing with `Ui::fixed`.

- The lying bar is mirrored like the taskbar of Windows: the first group begins at the right edge, the clock is at the left. The order that is kept is
  the same, so another language changes nothing in the settings, only the first group is called the right one there. `layout::mirrored` says so to the
  few places that think along the bar. An upright bar stays at the edge where the user has put it, and only what is in it is mirrored.
- The arrow keys follow the text in a field, by its first letter, and the layout in a row. Win and an arrow, and going to the neighbour above or
  beside, mean the side of the screen.
- Digits are the ones of the region (`util::zero_digit`) as long as it speaks the language of the interface, or else those of the file (`@digits`). The
  painter puts them in when it draws, next to Arabic letters or alone, so everything behind it counts with `0` to `9`. What was typed or copied keeps
  its own.

## Moving windows

Pointing at a preview can show the window whole, if that is switched on. Windows has no public call for it, only `dwmapi` number 113
(`wins::peek`). It ends with whatever closes the previews, and the guard ends it for a program that is gone.

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Virtual desktops

The public interface of Windows (`IVirtualDesktopManager`) only tells on which desktop a window is. Those that can do more are private and
change from version to version. So the island reads what Explorer writes into the registry (`platform/desks.rs`; the thread that waits for
changes there exists only while the island or the wheel needs it), and presses Win+Ctrl+→ and the like to change something. A notch of the
wheel is a step there, and so is a whole swipe on a touchpad (`core/wheel.rs`).

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. BirdBar has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when BirdBar ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

What was running before BirdBar has sent its icon to Explorer already. BirdBar asks for it as Explorer does after a restart, with `TaskbarCreated`: everybody
at the start, then those without an icon after 3, 12 and 40 seconds, again whenever Explorer's window was in front of ours for a moment, and when somebody opens the
panel with the icons. No window is asked more than eight times, so all of this comes to an end. A change to an icon we never heard of, which Explorer accepts, brings the icon too if it says enough.

Some messengers let their icon blink when somebody writes, and do nothing else. No message says so, but the picture is blank every other
time. Twice within 2.5 seconds is blinking (`core/blink.rs`): the app turns amber on the bar like one whose window flashes, and the pill names it if it does so for windows.
If the app has no window, a click on either is passed on to that icon, because starting some of these programs again gives a second one. When nothing
has come of it after a second, it is started after all. In general a click on an icon in the notification area may just as well open a menu, so for an app that
does not blink this is a line in its menu, off at first.

Menus of Windows stay on top by themselves, but what a program draws instead often does not. While such a window of a tray icon is in front, ours on
that screen go right below it. A window the taskbar would show does not have that effect, or the bar would be gone for as long as it is in front.

## Badges

`ITaskbarList3` in a program looks for the property `TaskbandHWND` on the taskbar and sends what it is told to the window in it, Explorer's list
of tasks. Ours carries a small window of our own there, `BirdBarTasks`, which looks at the badges and passes everything on, so Explorer has them too. Explorer's
taskbar gets the same property, since some versions of Windows keep it in front of ours. What was there is noted next to it and comes back when BirdBar
ends, and with `taskbar::restore` after a crash; without the noted window nothing is touched. A program that asked before BirdBar was there keeps
talking to Explorer until it is started again. How far a program is with something, such as Explorer with a copy, comes the same way.

The numbers of apps from the Store are not sent to any window. They are in the database that notifications are read from, and `badges.rs` waits for
changes there the same way.

## Search

`core/search.rs` gives every name points for what was typed: the name itself, its beginning, the beginning of a word, first letters, letters
with gaps, and least of all one slip of the fingers. Accents do not count in any language. Commands that end a session and the titles of windows
only match what was typed right. `core/habits.rs` lifts what was chosen before for the same letters.

Pages of the settings and tools of Windows are one short table in `shell/search.rs`, with more words for each in every language. Windows keeps a
longer list for its own search, but it took 17 seconds to read the first time and is full of things this computer does not have.
Files come from the index of Windows. If wanted, they come from Everything instead while that program runs: it is asked with a message to its window and
answers with one (`platform/files/everything.rs`). We never start it, and when it does not answer, the index does.

Shortcuts on the desktop count as apps when they start a program and the Start menu does not have it. The names of files that programs keep for
themselves, such as `node_modules`, are left out.

## What Windows knows about apps

- The pins of its Start menu come from `Export-StartLayout`, once, when the user asks for them. Folders are not in there, only the apps in them. Windows
  keeps its own file encrypted, and we leave it alone.
- The folders of its menu are the folders the shortcuts are in (`apps::sort_into_folders`).
- What an app offers in its menu is in a file named after its id (`platform/jumps.rs`). Microsoft does not document what it looks like. So it is read only when
  that menu opens, and the first thing in it that is not a shortcut ends the reading. Many apps list no files there and leave them to Windows; those come from
  `IApplicationDocumentLists`, which is documented, and only the ones on a disk of this computer that are still there.

## AI usage and agents

The AI usage island is off by default. When shown, it combines live readings with local files. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), the readings Orca keeps in `%APPDATA%\orca` (off at first; of each service only the account it read last), and files or addresses in a format of our own. A folder with such a file is watched, so that a change shows at once. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. When its `desktop-settings.json` says that it
works in WSL, `wsl.exe` reads the same files there, every five minutes at most and only while that distribution runs: looking must not start it. Numbers, bars and rings say what is left, unless the settings ask for what is used.

Who has several accounts of Claude gives each a folder with `CLAUDE_CONFIG_DIR`, and the status line of each writes a file of its own, named after that
folder. A session that waits keeps repeating the limits it heard last, so a reading only counts if it is not what the same session said before.

The island and its panel use the installed app's logo, with the tile removed for Claude and white marks darkened on light glass.
The fallback symbols in `views/marks.rs` are public domain outlines from Simple Icons (CC0). The panel shows the subscription,
a forecast when a limit may run out early, and the local reset time on hover. Only pressing Refresh shows progress.

Claude Code, Codex and Antigravity answer through their own tools by default. Claude Code runs `/usage` in safe mode.
A reply that cost anything stops further questions until restart. Codex uses its editor server, including for a confirmed saved
reset. An uncertain reset keeps the same request ID. Antigravity reports Gemini and third-party limits separately.
While usage is visible, `shell/ask.rs` schedules readings, taking resets and failures into account. `platform/tool.rs` removes
API keys from the child environment, starts each program in an empty directory and ends its entire job on timeout.

Warm-up is off for every account. It can send one short message by hand, after a reset within chosen hours or at up to four
local times. Only the tool's reading can authorize a send. `core/warmup.rs` checks the five-hour window, the weekly allowance
and the last attempt. BirdBar writes the log before sending, then checks the limits again. A retry needs a fresh reading
after the attempt. Missed times expire, and changing a setting cancels a pending manual request.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none. One inside WSL is not read: SQLite cannot lock it from Windows, and without the lock it could be damaged.

The sessions of GitHub Copilot come from `~/.copilot/session-state` (or `COPILOT_HOME`), where each has a folder with a list of events that only
grows. `core/copilot.rs` follows it: a session is done when an answer ends that wants no tool, and it waits while a question or a request for
permission has no answer. It reads the kinds and numbers of events and skips the words. Lists can have hundreds of megabytes, so the first look is at
the end only, and later ones at what was added. The files of the last two days are looked at every two seconds, and new ones are searched for every 15.
A crash leaves no event, so a session goes on only as long as the process named in its `inuse.<number>.lock` lives. That process and those that
started it also lead to the window: the one of the app, or the terminal. Nothing is looked for while this is off.

OpenCode keeps its sessions in `~/.local/share/opencode/opencode.db`, which is read the way the database of T3 Code is. Since its version 2 a session
says itself how it goes; before that its last message tells. A run nobody has heard of for a while counts as over. What it needs permission for is only
in its memory, so its own notifications are not held back. OpenChamber lets OpenCode do the work, so its sessions are among them.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`. Everything is read from there: it is opened read-only, with the SQLite that comes with Windows, and only when its size or time, or that
of its write-ahead log, has changed (`core/looks.rs`). Windows tells when something is written to that folder, so in between there is only one look a minute, for
those that run out. Asking Windows for the list has it write all of it anew, 280 MB each time with 30 notifications,
which a program that looks for changes takes for one. So that is only done when reading stops working, once a minute at most, and not again until something other than the
question itself has changed the file. Then the icon of the app is shown instead of the picture.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

New ones show in the pill or on a card in a corner. The card lies below whatever is open, and login codes stay in the pill. Whether others see the
screen is only asked when there is something to tell (`platform/privacy.rs`): Windows knows about presentations, screens that show the same, and programs that
take the picture through it. Those that take it from the graphics card go unnoticed.

All banners of Windows share one window. To hide them, it is moved below the screens each time it shows (`platform/wins.rs`). Windows gives it a new
place for the next one, so there is nothing to undo, however BirdBar ends. A banner with something to answer keeps its place, and so does one that no
new notification explains.

## Calendars

A `Date` is always a Gregorian one, in the files, in what is typed and in every sum. Another calendar is only a way to show it, chosen under
*Settings → General*: a second one for the small days below those of the month, or one by which months are laid out and days are named. Nothing of
this comes from tables of our own. Windows has it all in its ICU (`platform/calendars.rs`), which is loaded when such a calendar is first needed and
writes a day once: number, month, year, and the way a language puts them together. Where a month begins and ends follows from the numbers of its days
(`calendars::month`), so every calendar of months can be laid out by the same few lines. The lunar ones of East Asia are written as at home, also in
other languages, as Windows does it on its taskbar. Only the Vietnamese one is not in Windows, and is worked out from the moon and the sun
(`core/calendars.rs`).

A week begins with the day the region of Windows says, unless another one is chosen.

## Prayer times

`core/prayers.rs` works them out from the place of the sun (Meeus, the same as for the Vietnamese calendar), so they need no internet and no library.
Its head says how. The tests compare them with published times, those of the authorities of Turkey, Malaysia, Singapore and Indonesia among them;
they may be a minute apart. A method is called by the country of its authority, in the words Windows has for it, so its name needs no translation.
*Automatic* goes by the country of the town. **Where I am** gives none, so there, and for towns from older settings, the time zone of Windows decides.

They are worked out for yesterday, today and tomorrow, when the day, the time zone, the town or the settings change (`State::reckon_prayers`). The
minute of the clock does the rest. They stay in UTC until they are shown, as the clocks can change between two prayers. Isha comes later in Ramadan
by the Saudi method; which month it is says the Islamic calendar of Windows.

The island is off at first. The pill tells of prayers only while the island is on some screen or the pill at rest shows them (`State::prays`), under
the same rules as events. What is due in the same minute is told together. The town is shared with the weather. For somebody who has the prayer times
and then chooses a first town, the weather stays off (`Config::settle`), and Settings gets a switch for it.

## Timers and events

A stopwatch is a timer that counts up, and a break after focus is an ordinary timer. So both are in the same place. Each change is written down at once,
so they also outlive an update and a restart. The default sound at the end is the Windows alarm, played once. Quiet mode and full-screen games leave only the pill message. Reminders go with the minute of the clock too,
and one that was slept through is still told while its event has not begun. An event only gets a button to join when its text holds an `https` address
of a service known for video calls (`core/ics.rs`): a calendar may come from a stranger.

## Meters

One thread measures the computer, and only while a meter or its panel can be seen: every two seconds for the bar, every second for a panel, every
five next to a game. Hidden, it holds nothing open.

A basic display driver without a hardware card leaves the GPU off the bar. Other meters leave after two requested samples
without a source. A zero reading counts, as does an adapter without a connection. Islands explains missing readings and
rechecks when opened. Choices and group membership stay in the settings.

The load of the processor is the number the Task Manager of the same Windows shows. Since Windows 11 24H2 that is the part of the time in which it was
at work. Before, it was how much it got done compared with its normal clock (`% Processor Utility`), which is more when it runs faster than that.

Windows counts for every engine of every graphics card how long it ran for which program (`GPU Engine`), whoever made the card. `platform/counters.rs`
asks for these counters directly. The library that is meant for it (PDH) gives the same numbers, but takes a third of a second and 6 MB to begin with; a
reading takes less than a millisecond either way. `core/gpu.rs` adds up the programs on each engine, and the busiest engine stands for the card. With
several cards the busiest one is shown, and it stays until another has clearly more to do, unless one was chosen by its name. Only the displayed card is asked for temperature and fan speed
through `D3DKMT_ADAPTER_PERFDATA`. Asking would wake up a sleeping laptop GPU, so a chosen secondary card is left alone while idle.

The traffic is that of one adapter, the one that leads to the internet or the one that was chosen: what goes through a VPN goes through the real one too
and would count twice. Neither an adapter nor a drive that was chosen is forgotten while it is away. The disk island shows the first drive in the meantime,
the network island nothing, as the numbers of another connection would only mislead.

The list of programs in a panel comes from one answer of Windows about all processes, also those that nobody may open, such as the virus scanner.
`core/stats.rs` counts each to the app it works for, going from parent to parent. A window of its own makes it an app, and so does being started by the
desktop, by a service or by BirdBar. The number of a process that ended is given to a new one, so a parent has to be older than its child.

A click on one of them offers to end it, after a question. By then the list may be old, so a process is ended only if its number still belongs to the one
that was started at that moment, and never if Windows cannot go on without it. Neither the desktop nor BirdBar can be ended there, nor what belongs to
Windows, unless it has a window.

Full meters can show temperatures beside the usual readings. Compact and number-only meters keep their single reading, including
the Temperature choice on the graphics card. The Disks panel shows the hottest drive behind each volume. The bar follows the selected
volume or shows the hottest of all. The sampler caches each reading for ten seconds and leaves sleeping drives alone.

The Processor panel shows the model beside its heading and uptime below the load. It reads clock speed through PDH while open. If HWiNFO (*Shared
Memory Support*) or Core Temp run, BirdBar reads what they share, and that comes first: HWiNFO has the fan too. `core/sensors.rs` takes those bytes
apart and trusts none of them. The free HWiNFO stops sharing after 12 hours, until it is switched on again. For everybody else there is the helper.

## The temperature helper

BirdBar must never run as administrator itself: Windows would let nothing be dropped on it from Explorer, and every program opened from it would be one
too. And a driver that anybody may use for anything is what malware looks for. So the reading is done by `birdbar-sensors.exe`, a Windows service of
a few hundred lines, with [PawnIO](https://pawnio.eu), a signed driver that only runs signed modules and lets in only administrators and Windows
itself. Neither is there until somebody presses *Show temperature* and says yes to Windows.

What the service does: wait for an event, have the driver read one register of AMD or two of Intel, write one number, wait again. The number holds the
time, the temperature or what is wrong, all in 8 bytes, so nobody ever sees half of it. The registers are constants (`core/helper.rs`). The only thing
that is written on the way is the address of the register, which is how AMD's are read; the module of PawnIO does that. Monitoring programs take
turns there with the lock `Global\Access_PCI`, and so do we.

| | everybody signed in may | only administrators may |
|---|---|---|
| service `BirdBarSensors` | see it, start it | stop, change, remove |
| memory `Global\BirdBarSensors` | read | (only the service writes) |
| event `Global\BirdBarSensorsWake` | set it | |
| `%ProgramFiles%\BirdBar Sensors` | read, run | write |

The lists are in `sensors/access.rs`. There is nothing in there that could carry a command: the event has no content, and what somebody hands over when
starting the service is not looked at. Setting the event all the time gets one reading a second. If a name is taken already, the service does not use
what is there but ends. Windows takes every privilege from its process that it does not need. BirdBar in turn only believes a number that can be a
temperature.

Nothing runs when nobody looks: BirdBar asks while the temperature is on show. After 30 seconds without a question the service closes the driver, after 10
minutes it ends, and BirdBar starts it again when it is needed.

Putting it in place (`sensors/setup.rs`) is the one step an administrator is asked for:

1. BirdBar fetches the official setup of PawnIO, unless 2.2.0 or newer is there, and checks its SHA-256, which is written in the program.
2. After approval, `birdbar-sensors.exe --install <setup>` asks Windows for the path of its running image and checks it again with the file held open.
   It makes the folder, refusing one that leads elsewhere or has different rights, as somebody may have put something into it.
3. It checks the size and sum of the PawnIO setup in memory. Only administrators and Windows can read the copy it makes there. It checks that copy
   and its signature and holds it open while it runs. The setup gets its own variables because those of the user can point Program Files elsewhere.
4. It copies itself and registers the service with its path in quotes. An update goes beside the old copy and changes only the path in the
   existing service. The old copy stays until the new service gives a fresh answer. If it fails, the old path is put back and a service
   that was running is started again.

The code it ends with becomes a sentence in `shell/helper.rs`. What this cannot protect from is a program of the same user that replaces
`birdbar-sensors.exe` in the folder of BirdBar *before* somebody says yes to Windows. That is so for everything that is installed without an administrator.

The service runs from its own copy, so a new BirdBar may meet an old helper. The memory begins with the number of its layout (`FORMAT`). As long as that is
the same, the old one stays; otherwise the Processor panel offers to update it, which asks for an administrator again. So it only changes when it must.

*Remove* in the settings and removal during uninstall take away the service and its folder. If removal fails, an interactive uninstall stops
while BirdBar can still be used to try again. PawnIO stays, as other programs may use it. A silent uninstall
cannot ask for an administrator and leaves the service, which nothing starts any more.

## PC alerts

`platform/checks.rs` looks, `core/pc_alerts.rs` judges. Both work without an administrator and only read. Checks pause during a game and while the bar is hidden. The first look is three minutes after the start, then
once a day, and when Home is opened with an alert in the list, which may be solved by then. The drives are asked for their temperature every 15 minutes, as heat
only counts at two looks in a row. Alerts that are switched off are not looked for. Checks run on a separate thread.

| | |
|---|---|
| drives | the health log of NVMe, the failure forecast of SATA, the temperature against the limit of the drive itself |
| free space | less than 15% and less than 100 GB on the drive of Windows; over at 17% or 110 GB, or it would come and go |
| refresh rate | the highest Windows offers at the size in use. Not on battery, with a dynamic rate, in a remote session, for duplicated screens, or while a game has set its own |
| memory | the tables of the mainboard: DDR4 up to 2666 or DDR5 up to 4800 although all sticks can do more. Only full-size sticks, never laptops |
| blue screens | event 1001 of the last 30 days |
| restart | two keys in the registry, there for over a day |
| batteries | 15% or less, not charging; over at 25% or on the cable. They come from the look described under *Batteries* |

What cannot be read is no alert, and no sign that one is over either. Many boards name the basic speed of the memory as the most it can do until XMP or EXPO is
on; then there is nothing to tell.

The pill tells each alert once. It tells it again after 30 days, or when it went away and came back. While somebody wants quiet, plays, watches something in full
screen or is not there, it waits for a better minute. Until it is solved or dismissed, it stands above the notifications in Home. What was dismissed
stays away until it gets worse (`Alert::weight`): another blue screen, a further warning.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so BirdBar does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. BirdBar looks for a new version 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

Installed copies fetch only the release's own `BirdBar-Setup.exe` after a click. The file must match the size and SHA-256 published by GitHub
before it is written. Trial and portable copies open the release page instead. Setup uses `--quit` to close the bar and `/UPDATE=1` to restart it.
Older releases depend on these names. The next start compares the requested and running versions to report a failed update.

## First start and defaults

The three welcome pages introduce the bar with the language menu from Settings, offer theme, edge and (with several displays) screen selection, then show taskbar replacement,
the Windows key and Alt+Tab, and sign-in startup. The last switch reflects the existing Windows
startup entry. Enter advances the pages. On short screens the logo shares the heading and the
two choice pages leave out their introductory line. The bar starts with Windows taskbar pins.
Start follows those pins until its first edit. More apps holds the overflow. If a week or the
player would cover the lists, buttons in Home open the same Calendar and Music panels.
On short screens, Calendar uses shorter rows to keep the event field in view. When two dates
would overlap, it keeps the secondary date in the accessible label and the selected day's heading.

Windows notification access is requested when the welcome pages close, and again when the user selects
Notifications or presses Win+N, if Windows still needs an answer. Existing grants work immediately. Radio controls request access
on use. Wi-Fi scanning starts in its panel. Choosing **Where I am** asks for location. Typing a
town searches online. No sign-in or feed is needed at startup.

### Settings from older versions

The top-level `version` records the BirdBar release that wrote the file. The running bar saves
the upgrade once. Unversioned BirdBar files are recognized by the old week flag, named size
or AI exclusion list. A hand-written fragment with only current keys is left alone.
A newer or unreadable version skips the conversion.

For 1.5 and earlier, dimming turns off once. Every other value, list, pin and stored clip stays,
also the first day of the week and the unit of temperatures: **Automatic** is only for a new install.

## Files

On upgrade the clipboard merges the old encrypted `stash.dat` with `stash.json`. It keeps pins from both and removes the old list only
after writing its replacement. The picture format and filenames are unchanged. A timed midnight event keeps its `timed` flag.

Settings from 1.5 keep unknown sections, keys and island positions through edits. If `bar.screens` holds a screen selection,
per-display overrides use `bar.displays` alongside it. Clock seconds and keyboard visibility now live in `status`.

In `%LOCALAPPDATA%\BirdBar` (or the folder in `BIRDBAR_HOME`):

| | |
|---|---|
| `config.toml` | settings; read again when somebody else changes it; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data; `stash.json` is sealed |
| `habits.json` | what was chosen in the search for which letters: the last 400, only apps, tools and pages of the settings |
| `stash` | the pictures that were copied |
| `taskbar.txt` | there only while the taskbar is hidden |
| `pc-alerts.json` | alerts already shown or dismissed and the time Windows started waiting for a restart |
| `helper` | the PawnIO setup during installation |
| `timer.json` | the active or paused timer |
| `update.json` | which version ran last, and which one you have been told about |
| `warmup.json` | Last warm-up attempt and confirmed window per account |
| `playlist-order.json` | Spotify folder order and song order per playlist |
| `claude.json`, `claude-….json` | the last plan limits Claude Code reported, one file for each account |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `birdbar --try` starts beside the taskbar and takes no keys.
- `birdbar --render <view> out.png [light] [en|ar|pl|de|…] [contrast] [mdl2] [scale=1.5] [scroll=300] [set=status.seconds=true] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `bar-first`, `bar-basic`, `meters-basic`, `bare-pins`, `gpu-empty`, `disk-empty`, `settings-empty`, `home-first`, `welcome0`, `welcome1`, `welcome2`, `settings-basic`, `settings-remote`, `settings-power`, `weather-us`,
  `wifi-wait`, `wifi-auto`, `wifi-refreshing`, `vpn-wait`, `disk-wait`, `drives-wait`, `lyrics-wait`, `calendar-wait`, `fonts-wait`, `settings-status`, `settings-pill`,
  `month`, `calendar`, `notes`, `notes-many`, `note`, `start`, `start-insert`, `start-new-folder`, `start-folders`, `start-folder`, `start-rename`, `search`, `clips`, `clips-pictures`, `clips-large`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `pill-weather`, `widget-prayers`, `pill-prayer`, `pill-music-lyrics`, `lyrics`, `bar-quiet`, `update`, `updating`…
- `birdbar --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `BIRDBAR_HOME` is the data folder. Two copies with different folders can run at once.
- `BIRDBAR_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `BIRDBAR_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them, so the island uses the shortcuts of Windows.
