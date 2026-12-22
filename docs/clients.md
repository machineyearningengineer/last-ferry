# Clients, and sharing in the background

A website is one client. So is a phone, a Mac, an e-reader or a script. **They all use the same core, and none of them is special.**

## The shape

| Layer | Made with | Job |
|---|---|---|
| Core | Rust, one library | Fingerprints, lists, the index, copying, deciding what to share. No screens |
| Screens | Replaceable | Show things and ask the core |
| Web | `ferry.js` | Stays small and separate |

The screens will change every couple of years. The core shouldn’t.

## Which one for the screens?

Read in December 2026. All of these are new, and none has been tried here.

| | Runs on | Written in | For us |
|---|---|---|---|
| [Exact](https://github.com/expo/exact), from Expo | Web, iPhone, Mac, Android, Windows. Linux in progress | Its own language, TypeScript and Rust | **First choice.** Our core is Rust, it covers desktop and phone, and it’s built for agents to drive. “Early preview” |
| [NitroUI](https://github.com/margelo/nitro-ui), from Margelo | iPhone and Android | React and TypeScript | **Second choice.** Familiar, but the desktop would need something else |
| [Native Shell](https://github.com/longbridge/nsh) | All of them | TypeScript or Rust | Close to Exact. Check its licence first |
| [Rune](https://github.com/anomalyco/rune) | All of them | Rust | Draws everything itself, so it won’t feel like the phone it’s on |

**Folding phones.** Tried on an iPhone Duo simulator, iOS 27.3. An app is told where the fold is and how far it’s bent. A web page in Safari isn’t told anything, and `screen` always gives the size of the small outer display. So our web pages keep the middle clear at that size, and the apps should ask.

**How we choose:** build the same two screens, a shelf and a long chapter, in Exact and NitroUI on the same core. Compare scrolling, size, memory, a screen reader, and how well an agent could build and check it.

## Computers serve. Phones post

Sharing is on by default for things you’ve kept, and the first run says so with a switch. A phone can’t wait in the background for strangers to ask for pages. It can send pages somewhere that’s always on.

| Client | How it shares |
|---|---|
| Mac, Windows, Linux, home server | Serves all the time, within your limits |
| Android | Posts pages in scheduled jobs. Long background transfers are [limited to 6 hours a day](https://developer.android.com/develop/background-work/services/fgs/timeout) |
| iPhone | Posts pages when iOS allows. Serves only while the app is open |
| A browser tab | Posts while the tab is open |

Defaults: Wi-Fi only, charging only on phones, a daily limit, and never something you only glanced at. Sharing shows your internet address, and what you share, to whoever fetches from you. The first run has to say that.

## Seeing it on your shelf

| What’s true | On the cover | At the top |
|---|---|---|
| Private | Nothing. This is the usual case, so it stays quiet | Nothing |
| Shared | The outline of a lamp | “3 shared” |
| Being sent now | The lamp is lit, and dashes move under the cover | “Sending to 2 people” |
| Paused | Nothing | “Sharing paused” |

**Pause** sits beside it and stops everything at once. The marks differ in shape as well as colour, and a screen reader hears them after the title. `first.html` shows it with pretend sending. The engine has to count who it’s sending to before an app can show the real thing.

## Can a source ask you to share?

**Yes, as an option for each source. Never a rule of the format.**

| | |
|---|---|
| Asking | A source says `share: asked` or `share: needed`, and what counts |
| Proof | A number you report about yourself [can’t be checked](https://arxiv.org/html/2511.17260). So the source gives you a small job: send this page to that ferry. The ferry that gets it signs a receipt |
| Default | When a source is busy, people who share go first. Everybody else waits a little |
| Always free | The signed list, news of a new version, and withdrawals |
| Not everybody can | Someone on a metered phone needs another way in, or they’re shut out |

It only decides who that one source serves. Anybody else holding a copy can hand it to you without asking for anything.
