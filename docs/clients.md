# Clients, and sharing in the background

A website is one client. So is a phone, a Mac or a script. **None of them is special.** The program and the apps use the same engine, and a web page has a small one of its own.

## The shape

| Layer | Made with | Job |
|---|---|---|
| [Core](../core/README.md) | Rust | Decides what things mean. No files or network |
| [Engine](../engine) | Rust, around the core | Files, the index, copying, sharing. No screens |
| [Screens](../app/README.md) | Replaceable | Show things and ask the engine |
| Web | `ferry.js` | Stays small and separate |

The screens will change every couple of years. The engine shouldn’t have to.

## Which one for the screens?

**Exact.** We built the same shelf and the same 300-page chapter in Exact and NitroUI, on the same ferry, and tried both on an iPhone Duo simulator in December 2026.

| | Runs on | Written in | For us |
|---|---|---|---|
| [Exact](https://github.com/expo/exact), from Expo | Web, iPhone, Mac, Android, Windows. Linux in progress | Its own language, TypeScript and Rust | **Chosen.** Our core is Rust, it covers desktop and phone, and it’s built for agents to drive. “Early preview” |
| [NitroUI](https://github.com/margelo/nitro-ui), from Margelo | iPhone and Android | React and TypeScript | **Second.** It works well, but the desktop would need something else |
| [Native Shell](https://github.com/longbridge/nsh) | All of them | TypeScript or Rust | Close to Exact. Check its licence first |
| [Rune](https://github.com/anomalyco/rune) | All of them | Rust | Draws everything itself, so it won’t feel like the phone it’s on |

**Folding phones.** Tried on an iPhone Duo simulator, iOS 27.3. An app is told where the fold is and how far it’s bent. A web page in Safari isn’t told anything, and `screen` always gives the size of the small outer display. So our web pages keep the middle clear at that size, and the apps should ask.

### What we saw

| | Exact | NitroUI |
|---|---|---|
| Size of the app | **8 MB** | 23 MB |
| Memory, 300-page chapter | **340 MB** | 389 MB |
| Processor time, ten fast scrolls of it | 0.64 s | **0.49 s** |
| Screen readers and agents | **Each cover is a button that says its name** | Covers were loose words until you add more |
| The Duo’s camera corner | **Kept clear unless you say otherwise** | Yours to work out |
| Checks before it runs | **Warns when a list could cost too much, and tests can fold the phone** | TypeScript’s own |

Both scrolled without a blank page. These are single runs on a simulator, so small differences mean little, and a real phone could differ.

**On an open Duo,** the Exact shelf has three covers each side of the crease. The chapter shows two pages, like a book. Folding it keeps your page.

**On a Mac,** the same screens run in an ordinary window. Exact doesn’t draw dashed borders there and shows a font with many weights only at its lightest, so our dashes are drawings and each weight is its own file.

**Not tried yet:** Android and Windows. Exact’s checker accepts these screens for Android, but we haven’t run them there. It refused them for the web, so the web keeps `ferry.js`.

**The checker can be wrong.** It passed widths written as `calc(… / 3)`, and iOS then refused them and showed nothing. So we look at every screen on a simulator as well.

**The risk** is that Exact is an early preview and has its own language. So the screens stay thin: which pages go side by side, and where you are, belong in the engine. If Exact stops, we lose the screens and nothing else.

## Computers serve. Phones post

**Today, only a computer shares with other people,** and only once you run `ferry share`. The phone app sends to your own devices. The rest of this part is the plan.

Sharing will be on by default for things you’ve kept, and the first run will say so with a switch. A phone can’t wait in the background for strangers to ask for pages. It can send pages somewhere that’s always on.

| Client | How it shares |
|---|---|
| Mac, Windows, Linux, home server | Serves all the time, within your limits |
| Android | Posts pages in scheduled jobs. Long background transfers are [limited to 6 hours a day](https://developer.android.com/develop/background-work/services/fgs/timeout) |
| iPhone | Posts pages when iOS allows. Serves only while the app is open |
| A browser tab | Posts while the tab is open |

Planned defaults: Wi-Fi only, charging only on phones, a daily limit, and never something you only glanced at.

Sharing shows your internet address, and what you share, to the people you invited, or to anybody if you make the shelf public. The first run has to say that. [Who learns what](privacy.md).

## E-readers

**Ferry doesn’t run on a Kindle, a Kobo or a reMarkable.** What works today is copying the file over yourself, because a chapter Ferry copies is an ordinary CBZ.

| | Does it open a CBZ? |
|---|---|
| Kobo | [Its list of files](https://help.kobo.com/hc/en-us/articles/360017763713-File-formats-your-Kobo-eReader-and-Kobo-Books-app-support) has CBZ and CBR |
| Kindle | CBZ isn’t on [Amazon’s list for Send to Kindle](https://www.amazon.com/gp/help/customer/display.html?nodeId=G5WYD9SAF7PGXRNA) |
| reMarkable | [Its list](https://support.remarkable.com/s/article/Which-file-types-are-supported-on-reMarkable) has PDF and EPUB, not CBZ |
| Any of them with KOReader | [KOReader](https://github.com/koreader/koreader#main-features) opens CBZ, and runs on all three. It’s a separate reader you install yourself |

We haven’t tried Ferry’s files on any of them.

**OPDS with KOReader is planned.** KOReader can [browse an OPDS list and download from it](https://koreader.rocks/user_guide/), so chapters could come over Wi-Fi. No ferry serves one yet. To Ferry, an e-reader on your Wi-Fi is another computer, so it’s a stranger. An invitation is proved by another ferry, and KOReader isn’t one. How it gets in isn’t decided.

## Seeing it on your shelf

| What’s true | On the cover | At the top |
|---|---|---|
| Private | Nothing. This is the usual case, so it stays quiet | Nothing |
| Shared | The outline of a lamp | “3 shared” |
| Being sent now | The lamp is lit. The line under a cover is only ever how far you’ve read | “Sending to 2 people” |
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
