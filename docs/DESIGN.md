# How BirdBar works

The crates keep the `smooth-` names of [Smooth](https://github.com/fursonek/smooth), which BirdBar is based on, so that changes from there still fit.

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
sensors  a second program: the service that reads the temperature of the processor
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it. `sensors` runs with the rights of Windows, so
it is kept as small as it can be, and what it shares with the shell is in `core/helper.rs`.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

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
A program with no icon in its file is asked for the one its window shows.

BirdBar draws its logo from the 256-pixel picture in one of six icons in the program file. The file keeps the first one.
The drawings are in `docs/logo`.
The Start menu shortcut remembers the chosen icon by its number, so those numbers must stay the same across updates.

### One look

`ui.rs` holds the scales: `ty` for text, `round` for corners. Views use those names, not numbers. A view asks for plain (400) or strong (600) text;
the painter turns that into the cut BlackBird wants there (500, 600, 700, and BlackBird Display once in a view). A test in `shapes/color.rs` holds
every colour that is written with to 4.5 to 1 on the glass and on cards. Time is written by `date::span` and `date::rough` only.

The typeface is part of the program (`shell/typeface.rs`): the small cuts with Latin, Cyrillic and Arabic. DirectWrite reads them from memory, and letters
they do not have come from Windows.

### Finding a setting

The search in the settings has no list of its own. It lays out every page and leaves out the rows that do not mention the words (`List::wanted`), so what it
finds are the real switches, and a new setting is found without doing anything for it. English is understood in every language.

Rows that belong together share one card. How tall it gets shows only at the end, so a page is laid out twice, first without painting (`List::paint`).
Plain switches go into a grid of two columns, with what there is to add as a tooltip.

### From right to left

Views are written from left to right. For Arabic `views::directed` turns on `Painter::flip`: places are mirrored while painting, and what the view
recorded (`Out`) is mirrored after it. Pictures, players (`Ui::upright`) and the bar itself are not. The direction of a text comes from its first
letter, so an Arabic title is right in the English interface too. `i18n::whole` keeps `296 GB` in order inside a sentence.

Nothing that lives on the graphics device may sit in a `thread_local`: it would be let go after the device is gone, and the program would end
with an error, which the guard takes for a crash.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Five things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame;
- a spring that runs while the screen is off can get stuck without anybody hearing of it, so what has arrived is put in its place once more when the
  screen is back (`Glass::settle`).

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

While a part of the screen is picked for a screenshot (Win+Shift+S), the bar goes behind the window for that and stays there (`wins::capturing`).

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the pill. While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into the pill.

Something dragged over the bar from another program is for the app under the pointer (`App::takes`). Let go, a file is opened with that app; held for half
a second, the window of the app comes forward to take it. A drop on the pill or on something that opens no files goes to the list only while clipboard history is on.

## Playlists

Spotify comes with a command-line tool of its own, `spotify_cli.exe`. `platform/spotify.rs` runs it and `core/music.rs` takes its answers apart. It talks
to the running app, so BirdBar has no key and no sign-in, and it works without Premium, which the interface for developers does not.
They open out of the player in Home and take the room of the tabs, so there is one list to scroll. The extra room for PC alerts is only needed while notifications are on show.

- It is asked only while the playlists are on show, and once more when a song ends there. Looking never starts Spotify: that takes a click.
- Told to play one song, Spotify goes on with suggestions afterwards. So a song is put in the queue and skipped to, and the playlist goes on behind it.
  If something else comes up, because songs were waiting in the queue, it is played on its own.
- Only addresses that begin with `spotify:` go back to the tool, so that no name can be taken for one of its switches.
- The wheel over the player changes Spotify itself or the program in the Windows mixer. The pill still changes Windows. Only one call runs at a time. Turns during a read wait for the level, and during a write only the last level is kept.
- Sorting and dragging change the view here alone. Each folder remembers addresses, so new playlists come first and names may repeat.
- The tool lists the oldest song first and says neither how the app sorts a playlist nor when a song was added. So the list is turned around, unless a playlist was told
  to start with its oldest. Of a very long playlist only the songs on that end are listed.
- Song pictures are looked up in batches around the visible rows. A change of place cancels the old list's requests.
- Covers come from the servers of Spotify (`music::is_cover`), without anything that says who asks.
- "Liked Songs" is missing, because the tool does not hand it out. With an older Spotify without the tool, the switch stays in Settings and the player has no Playlists button.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `birdbar --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Only on the other screens

With `screens = "others"` the main screen keeps the taskbar of Windows, its keys and its tray icons. Only the setting "Show my taskbar on all
displays" is switched off, which also gives the space of those taskbars back. What it was before goes into `taskbar-others.txt` first, and the guard,
the next start and the end of the Windows session put it back in the same way as the main taskbar.

As nothing of ours is on the main screen, there is an icon in its notification area (`platform/own_icon.rs`). A click opens the settings, also when
the other screens are gone, and the menu of it ends the program.

There is no keyboard hook then, so nobody tells when the language of the keyboard changes. It is asked for every 400 ms, and only while the bar can be
seen and there is more than one language.

The language menu switches the whole session through the text services of Windows, as Win + Space does (`layouts::choose`). A message to the window in front is
not enough: the desktop and apps from the Store ignore it.

## Pinned panels

One panel is open at a time, and closes with a click elsewhere. Pinning it moves it from `Shown::panel` to `State::pinned`, so whatever closes the open
panel never meets it. There is one pin of each kind (`State::pin_no`); the pages of Quick settings and the parts of a joined island share theirs.

- It stays exactly where it was (`Hold`), as the same piece of glass: only the pin changes. One that grew out of an island keeps the place of that island
  (`Hold::Island`, `Overlay::change_seat`), and shrinks back into it when it is unpinned. The other islands arrange themselves around it (`layout::hold`). While it is there, other panels float beside it instead of growing out
  of the bar. If it has the place of the pill, the pill shows on its far side for as long as it has news (`layout::beyond`).
- Each has a surface of its own (`Slot::Pin`) in a layer below everything that opens out of the bar. `layout::beside` finds the closest free place for
  whatever opens next to them. Those that are there already never move.
- Something full screen hides those on its screen. What they show is not measured meanwhile (`App::open_panels`) and is asked for again afterwards.
- Clicks in them leave the keyboard where it is. Only a field takes it (`App::type_in`). `App::settle` gives it back as soon as nothing here needs it, also
  after a menu.

## The menu of the icon

A screen without a bar has our icon next to the clock of Windows. Its menu is one of our own (`shell/popup.rs`): an `Overlay` without islands, made for that
screen when it is wanted and dropped when it has faded. It takes the keyboard, so a click anywhere else closes it.

## Waiting and refreshing

What waits for its first data shows its own shape, painted by `Ui::bone` and `Ui::bones`, never a word like "Loading". One light passes over all such places of a
page (`parts::Shimmer`). The compositor moves it, it goes with the last of them, and there is none with animations off. `Ui::waits` tells screen readers,
as `Ui::say` does for whatever is only written and cannot be pressed.

What is there already stays while it is looked up again. Only the Refresh button says that it works, and only when somebody has pressed it (`State::asked`):
until the answer is here, but for 0.6 seconds at least, or a quick answer would look like a flicker.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the pill, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether the pill has something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- A game takes its own screen only. The bar of another one stays, with its figures and its clicks (`App::make_way`).
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, BirdBar listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Joined islands

`bar.order` still lists every enabled island. Versions without groups ignore `bar.joined`. Each group shares the glass of its first member.
The bar measures and draws the parts in group order and listens to all their topics. Dragging moves them together. Switching one off takes it
out of the group, so switching it on again gives it a glass of its own.

Pointing at the glass previews one scrolling panel. Each section opens its own full panel, where Back leads to the group.
Only the full panels ask for lists of apps.

## Figures

`platform/stats.rs` measures only what is on show (`stats::Ask`). Load and memory of the graphics card and the speed of the processor come from
the counters Task Manager reads (`pdh.rs`), temperature and fan of the card from its driver. With several cards, the one with the most memory of its
own counts, and it stays the same whatever the load.

Windows has no temperature of the processor for ordinary programs. It takes a driver, and only an administrator may talk to one. If HWiNFO (*Shared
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

Drives tell how warm they are to anybody who asks (`platform/drives.rs`), with the limit they set themselves, and the colours go by that limit. Old SATA
drives may not answer, and then there is nothing to show. One can take a third of a second, so they are asked every ten seconds, and only while the
*Disks* panel or its section in a group is open. A drive that sleeps is left alone.

## PC alerts

`platform/checks.rs` looks, `core/pc_alerts.rs` judges. Both work without an administrator and only read. The first look is three minutes after the start, then
once a day, and when Home is opened with an alert in the list, which may be solved by then. The drives are asked for their temperature every 15 minutes, as heat
only counts at two looks in a row. Alerts that are switched off are not looked for. All of it takes about half a second on a thread of its own, most of it waiting for hard disks.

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

## Batteries

`platform/batteries.rs` looks at wireless devices, `core/batteries.rs` says which of them the bar shows. A look goes to two places:

- **Logitech with a receiver or on a cable**, in their own language, HID++ (`core/hidpp.rs`). BirdBar only asks: name, kind, a number that tells the device
  from others, and the level. Each question has a mark of ours, so G HUB can ask at the same time. The first look finds out who is there and how each
  tells its level; after that it is two questions: the level, and whether it is still the same device. A device that does not answer is asleep and keeps the level it told last.
  What there is to know about the questions came from [Solaar](https://github.com/pwr-Solaar/Solaar),
  [OpenLogi](https://github.com/AprilNEA/OpenLogi) and [BatteryHub](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor), and so did the voltages of the batteries.
- **Bluetooth**, where Windows knows the level of many devices. What belongs to one device has the same container id; names do not tell them apart.

Devices do not announce their level to everybody, so they are asked: every 15 seconds while the panel is open, every two minutes for the bar, every ten
only for the alert, and two seconds after something was plugged in. Never during a game or with the screen off, and nothing stays open in between. Without
the island and the alert nobody is asked at all.

Tried on a PRO X 2 DEX. The other ways to tell a level (`Gauge`) have tests, but no device here.

## AI usage

BirdBar reads the limits of Claude, ChatGPT Codex and Antigravity through their own tools (`claude`, `codex` and `agy`).
The tools are already signed in, so BirdBar never sees a sign-in or switches accounts. `platform/tool.rs` runs each tool without a window,
below normal priority, in an empty folder, in a job that ends everything it has started. A reading has two minutes to finish.
Variables that could change the account or charge a key are left out.

`core/usage.rs` keeps limits for individual models separate from those for the whole plan. Antigravity gives Claude and GPT a separate
set of limits, so they share a second account in the panel. ChatGPT Codex keeps the account id `codex` in saved settings.

Each service is asked on a thread of its own and never twice at once: every ten minutes and a minute after a limit has started over, but only while the
island, its panel or its rows in Settings (including search results) can be seen. Opening one of them asks at once if the numbers are older than a minute. After a failure
the pause grows to an hour, and the last numbers stay, with their age (`Reading::due`).

### Starting the 5 hours

Some plans have a limit for five hours that begins with the first message. A short message sent early makes them end early, too. It costs a little of the week,
so `core/warmup.rs` is strict, and has the most tests:

- only with numbers younger than three minutes, read since the last reset, that show no running window and less than 95% of the week used;
- once for each window. What is sent is written to `warmup.json` *before* it goes out, so a restart cannot send it again;
- two looks at the limits afterwards tell whether it worked. If not, there is one more try after half an hour, and then none for five hours;
- a set time that is more than half an hour ago is skipped: the computer was asleep.

The message goes to the lightest model, without tools, settings or memory of the user. Antigravity gets `useG1Credits: false` with it, which keeps it off paid
credits; a version that does not know the setting refuses to start. If no light model is found, nothing is sent. In automatic checks (`BIRDBAR_TEST`) nothing is ever sent. No poll
waits for the right moment: `decide` says when something can change, and a timer is set for then.

A service can give an end for a window that nobody has started, always five hours ahead. It moves along with the clock, and that is how it is told apart
from a real one with nothing used yet (`warmup::opened`).

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. BirdBar has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when BirdBar ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

The number on the button of a chat program comes another way. `ITaskbarList` asks the first `Shell_TrayWnd` for the window that keeps the list of
tasks, in the property `TaskbandHWND`, and sends its requests there. Ours names a window of our own, which keeps the small picture of
`SetOverlayIcon` and passes every request on to Explorer's. A program asks for that window once and holds on to it until it is gone. So one that
was running before BirdBar started may go on talking to Explorer directly, and shows its badge here after its own next start. When
BirdBar ends, programs find Explorer's by themselves, and ours again with the next change of their badge.

## Faces

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log (`core/looks.rs`).

The list of notifications comes from there too. Asking Windows for it makes Windows write to that very file, which looks like news and leads to the next
question: on some computers that went round at 30 MB a second. Windows is only asked if the file cannot be read, twice a minute at most.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so BirdBar does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. BirdBar looks for a new version 40 seconds after it starts and once a day, and
tells about each version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `BirdBar-Setup.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

The setup does the rest, so that Windows lists the right version and there is one way to replace the program, not two:

1. The download goes to `update` in the data folder, and `update.json` notes which version is being tried.
2. The setup runs silently with `/UPDATE=1`. It asks the running copy to end (`--quit`), as it does when somebody starts it by hand.
3. It replaces the program and starts it again. If it could not, the old one is still there, and it starts that one. Explorer does the starting: what the
   setup starts itself inherits the restrictions Inno Setup puts on it, and hands them on to every program that is opened from the bar.
4. Whichever starts compares itself with the note, and says that there is a new version, or that it did not work.

A copy that was only downloaded has no setup to replace it. There the button opens the page of the release.

So three things have to stay as they are, because older versions rely on them: the name of the file in a release, `--quit`, and `/UPDATE=1`. In the
notes of a release, everything under the heading `العربية` is shown to those who use the program in Arabic, and the rest to everybody else.

## Files

In `%LOCALAPPDATA%\BirdBar` (or the folder in `BIRDBAR_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `screen.json` | your data |
| `playlist-order.json` | your order of playlists and folders, and which playlists start with their oldest song |
| `pc-alerts.json` | which PC alerts were told and dismissed |
| `stash.dat` | what was copied, encrypted by Windows for this user (`platform/secret.rs`) |
| `stash` | the pictures that were copied |
| `warmup.json` | when the last message went to each AI account |
| `empty` | an empty folder in which the tools of AI services run |
| `taskbar.txt` | there only while the taskbar is hidden |
| `taskbar-others.txt` | there only while Windows shows no taskbar on the other screens; what its setting was before |
| `helper` | the setup of PawnIO, only while it is being installed |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `birdbar --try` starts beside the taskbar and takes no keys.
- `birdbar --render <view> out.png [light] [pl] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `start`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `ai-plain`, `ai-troubles`,
  `bar-ai`, `bar-ai-names`, `settings-ai`, `bar-joined`, `widget-joined`, `widget-joined4`, `menu-join`, `settings-bar`, `playlists`, `playlist-songs`, `playlist-queue`, `playlist-order`, `song-order`, `player-volume`, `settings-find:word`, `pill-timer`, `pc-alerts`,
  `pill-alert0` to `pill-alert7`, `bar-batteries`, `bar-batteries-all`, `widget-batteries`, `batteries-settings`… `scroll=200` moves the list in it. `settings-bar` starts at Joined islands. Use `scroll=0` for the top.
  The temperature helper has `heat-` and a state (`offer`, `fetching`, `asking`, `declined`, `on`, `outdated`, `blocked`, `virtual`…), with `-card`, `-settings` or `-toast`
  after it for the other places it shows in.
- `birdbar-sensors --check` prints what there is of the helper, the driver and the processor, and who may do what with them. It changes nothing. As administrator
  it sees more, and reads the temperature itself.
- `birdbar --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `BIRDBAR_HOME` is the data folder. Two copies with different folders can run at once.
- `BIRDBAR_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `BIRDBAR_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard,
  and it offers the temperature helper in a virtual machine too, where that can be installed but finds nothing to read.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees. `ai` asks the AI services on this PC, or those named after it.

## Left out on purpose

- An assistant to chat with: not before 1.0. It needs keys, a renderer for answers, and a good reason to be in a shell.
- AI services that only their website knows the limits of (Cursor, the Gemini app, Perplexity): that would take the sign-in out of a browser.
- Switching between accounts of an AI service, which is the business of its own tool.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.
