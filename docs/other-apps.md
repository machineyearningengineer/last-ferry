# Read your shelf in another app

KOReader runs on Kobo, Kindle, reMarkable, PocketBook, Android and Linux. Mihon runs on Android. Both can read straight from Ferry on your computer, over your own network. Nothing is on until you make a password.

## Before you start

- **Ferry has to be running** on the computer with your comics, and both have to be on the same network.
- **It isn’t a private line.** These apps can’t open one. Anybody who can watch your network can read the password, the names of your comics and the pages, and can use the password until you end it. At home that’s the people on your Wi-Fi. Don’t use it on a café’s network.
- **The password only opens your shelf for reading.** It can also say how far you’ve read. It can’t add, remove or change a comic.

## Make a password

Make one for each app, so you can end one and keep the other.

**In the app:** open **⋯**, then **Read in another app**. Type a name, such as “Kobo”, and press **Make a password**. Leave it on the screen while you set up the app, because it’s only shown once.

**On the command line:**

```sh
ferry share --network ~/Comics        # leave this running
ferry password Kobo ~/Comics          # second terminal, same folder
```

Either way you get an address, a username and a password. Private series stay hidden unless you turn on **Show it private series**, or add `--private`.

## KOReader

### Add Ferry

1. Open the top menu, then the magnifying glass, then **OPDS catalog**.
2. Press the menu in the top left corner, then **Add catalog**.
3. Type a name, such as “Ferry”, then the address, username and password. The address starts with `http://` and ends with `/opds`.
4. Press **Save**, then open **Ferry**.

Choose a series, then a chapter. **CBZ** downloads it, so you can read with no network. **Page stream** shows it a page at a time and keeps nothing.

### Let your place follow you

Chapters you download with **CBZ** can keep your place the same in both. You set this up once.

1. Open a chapter, then the top menu, the crossed tools, and **Progress sync**.
2. Press **Custom sync server** and type the same address as before, ending with `/opds`.
3. Press **Register / Login**, type the same username and password, and press **Login**. There’s nothing to register. It says “Logged in to KOReader server”, and means Ferry.
4. Turn on **Automatically keep documents in sync**.

KOReader now sends your page when you close a chapter, and asks Ferry when you open one. If you’re further on in Ferry, it offers to go there. To let it go back too, see **Sync behavior**. The last page marks the chapter as read in Ferry, and nothing KOReader says marks it unread.

- **KOReader has one sync server for everything.** If you use another, this replaces it, and your other books stop syncing there.
- **Only chapters downloaded from Ferry count.** A page stream doesn’t sync, and neither does a file you copied over another way, unless you’ve also downloaded it from Ferry. Leave **Document matching method** on **Binary**.
- **The last one to speak wins.** If KOReader was offline, an older place can arrive late.

## Mihon

Mihon reads from Ferry through its Komga extension. Komga is another program for serving comics, and Ferry answers the part of its language that Mihon uses. The extension isn’t made by Mihon or by us, and Ferry doesn’t come with it.

### Add Ferry

1. Get Mihon’s extension for Komga. [Komga’s own documentation](https://komga.org/docs/community#readers) lists it under **Readers**.
2. In Mihon, open **Browse**, then **Extensions**. Install **Komga** and trust it.
3. Open its settings, by the gear beside **Komga**.
4. Press **Address** and type the address from Ferry. It starts with `http://` and ends with `/opds`.
5. Press **API key** and type the password from Ferry. Leave **Username** and **Password** empty. They won’t work here.
6. Go back to **Browse**, then **Sources**, and open **Komga**.

Your series are there, with covers, search and filters for what you’ve read. Chapters open a page at a time, and you can download them.

### Let your place follow you

1. In Mihon, open **More**, **Settings**, then **Tracking**. Scroll down and press **Komga**.
2. Open a series from Ferry and press **Add to library**. It says **1 tracker**.

When you finish a chapter in Mihon, Ferry marks it as read. To bring over what you read in Ferry, open the series in Mihon and press **1 tracker**. Pulling down to refresh doesn’t do it.

- **It’s whole chapters, not pages.** That’s all Mihon’s tracker sends.
- **It means everything up to there.** Finish chapter 10 in Mihon, and Ferry marks 1 to 9 as read too. Nothing Mihon says marks a chapter unread.
- **Chapters go by number, and keep it.** A chapter with no number, a chapter 0, or one that starts again at 1 in the next volume gets a free number near its place. So it can look different in Mihon.
- **Adding chapters never changes what Mihon has said.** If you add chapter 5 after Mihon saw 1 to 10, finishing 10 doesn’t mark 5 as read, because Mihon may not know about it. Finish 5 itself. If you replace a chapter’s file with another version, pull down to refresh the series before you read it.
- **Two editions of a chapter share its number.** If one of them turns out to be another chapter and you rename it, both get new numbers. Pull down to refresh the series before you read on. Until then, finishing either one in Mihon marks nothing in Ferry.
- **The numbers are only on this computer, in Ferry’s `yours.db`.** If you lose that file or put an older copy back, Ferry may give chapters other numbers than Mihon remembers, and finishing one could mark the wrong ones as read. So before you read on, refresh each series in Mihon and look at its chapter numbers.
- **It stopped after you cleared Mihon’s cookies?** Open Ferry in **Browse** once. The tracker uses a cookie from there. It only opens one series’ details at a time, and your place in it.

## End it

In the app, **⋯ → Read in another app → End**. On the command line, `ferry revoke Kobo ~/Comics`. It stops working at once. Chapters it downloaded stay on the device. If the password got out, end it and make another.

## If it doesn’t work

| What you see | What to do |
|---|---|
| Mihon says “HTTP 404, check website in WebView” | The password is wrong or has ended, or it’s in **Password** and not **API key** |
| It can’t connect | Check that Ferry is running, and that both are on the same network. Guest Wi-Fi often keeps devices apart |
| It says “Catalog not found” | The password is wrong or has ended. Ferry tells a stranger nothing else. End it and make another |
| It worked yesterday | Your computer may have a new address. Ask your router to always give it the same one, then change the address in the other app |
| There’s no CBZ button | That chapter isn’t one CBZ file. Use **Page stream** |
| Your place doesn’t follow you | Download the chapter again from Ferry, and check **Progress sync** has Ferry’s address and is logged in |
| A series you copied from somebody else is missing | It’s private until you share it. Share it, or end this password and make one with **Show it private series** on |
| A new chapter is missing | Ferry may still be reading it in. Open the list again in a minute |

## Other apps

Any app that reads OPDS 1.2 and sends its password without being asked first should work. We’ve only tested KOReader 2026.07.1, and Mihon 0.21.3 with Komga 1.6.78, both on Android. An app that waits to be asked gets “not found”, because Ferry doesn’t tell strangers it’s there.
