# The iOS app

`apps/ios`: the live in the owner's hands, on an iPhone. SwiftUI, no third-party package. It speaks to the same server routes as
the page ([studio-control.md](protocol/studio-control.md)); nothing was added there for it.

```
iPhone ═ HTTP, in the WireGuard tunnel ═▶ freewheel-server ─▶ freewheel-studio
```

The page (`apps/web`) stays for computers and for the moderators, who install nothing (M2 step 10). The box's settings and
the phone as a camera come later (M5, M9).

## The rules of a screen

They are those of `@voila.dev/ui-mobile` (the kit of the Tries app), drawn with the system's own components.

- **One screen, one action**: the full-width button at the foot, under the thumb. Its label is a verb and its object. At most one
  other, outlined, under it. A list or a record has none: its rows open what they name.
- **Five kinds of screens**, no sixth: *list*, *record*, *step* (one question, where the flow stands), *action* (what will happen,
  then the button), *done* (what happened, what comes next).
- A flow asks one thing per screen. Back never loses what was said.
- Once a day (start, stop, connect) ends on a *done* screen. Many times a day (scene, text, sound) comes straight back to the
  live, with a word for a moment.
- **The exception: *Private*.** It asks nothing, and it is one touch away on every screen during a live: the main button of the
  live, an eye at the top of the others. Coming back on air is an action screen, which shows what the camera sees first.
- Nothing is shown as done before the studio did it. Not done or not heard: an alert says which.
- Black and white; a colour only where it means something. Light and dark, large text, VoiceOver names.

## The screens

| Screen | Kind | Its action |
|---|---|---|
| **Connection** · Welcome | action | Connect to my server |
| Address (1 of 2) | step | Continue |
| Check (2 of 2): tries it, and says what to do when it fails | step | Try again |
| Connected | done | Open the control room |
| **Live** | record | Hide the camera · Come back on air · Start the live, whichever matters now |
| Start: camera, platforms, all set (3 steps) | step | Continue, Start the live |
| You are live | done | See the live |
| Come back on air | action | Show the camera |
| Scenes, then one scene | list, action | Put on air |
| Hold the scene | action | Hold the scene · Let the scene change |
| Text on screen, then one text or number | list, action | Show on screen (Take the text off) |
| What happens, then one screen per thing to say, then all of it | list, step | Continue, Send on air |
| Sound | action | Cut the sound · Give the sound back |
| Cameras, platforms, screens, then one of each | list, record | — |
| Stop, in the « ⋯ » menu | action | Stop the live |
| The live is over | done | Back to the control room |
| **Recordings**, all of them, one, the box, the server's disk | record, list | — |
| **Settings** · Server | action | Change server |
| Previews, Screen during a live | one choice | touched, it is kept |
| About | record | — |

A row that would lead to a list of one leads to that one.

## How it is made

| Part | What it holds |
|---|---|
| `FreewheelKit/Sources/StudioDomain` | What the server tells and what people ask, as values; what follows from them (stage, notices, scenes) |
| `FreewheelKit/Sources/ControlRoom` | The link to the server, the live's state, an address as people type it |
| `Freewheel/Interface` | The kit: button, rows, banner, badge, steps, done |
| `Freewheel/{Connection,Live,Recordings,Settings}` | The screens |
| `Freewheel/Localizable.xcstrings` | Every word, in English and French. Xcode makes a symbol of each: a missing one does not compile |

- **Out of sight, it costs nothing**: no link, no preview. Previews are asked one after the other, as the page does; a setting
  spares mobile data (one every 5 s, or none).
- **Plain HTTP to private addresses only** (`Config/Info.plist`): the tunnel encrypts it. Anything else must be HTTPS.
- The server's address stays on the phone. The server knows the phone by its address in the tunnel
  (`FREEWHEEL_OWNER_ADDRESSES`): there is no password in the app.

## Try it

```
open apps/ios/Freewheel.xcodeproj                                    # then Run
swift test --package-path apps/ios/FreewheelKit                       # what has no screen, in seconds
bun run --filter @freewheel/control-room-lab app                      # a whole live on a simulated iPhone
```

The last one makes its own simulator, starts the real server and studio, touches the app as a person would from the first
screen to the end of the live, then reads in the studio's log that it did what was touched. Its pictures are in
`.cache/control-room/pictures/`.

On a real iPhone: choose your team in Xcode (*Signing & Capabilities*), then Run.
