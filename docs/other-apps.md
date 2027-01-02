# Read your shelf in another app

KOReader runs on Kobo, Kindle, reMarkable, PocketBook, Android and Linux. It can read straight from Ferry on your computer, over your own network. Nothing extra to install, and nothing is on until you make a password.

## Before you start

- **Ferry has to be running** on the computer with your comics, and both have to be on the same network.
- **It isn’t a private line.** These apps can’t open one. Anybody who can watch your network can read the password, the names of your comics and the pages, and can use the password until you end it. At home that’s the people on your Wi-Fi. Don’t use it on a café’s network.
- **The password only opens your shelf for reading.** It can also say which page you’re on. It can’t add, remove or change a comic.

## 1. Make a password

**In the app:** open **⋯**, then **Read in another app**. Type a name, such as “Kobo”, and press **Make a password**. Leave it on the screen while you do step 2, because it’s only shown once.

**On the command line:**

```sh
ferry share --network ~/Comics        # leave this running
ferry password Kobo ~/Comics          # second terminal, same folder
```

Either way you get an address, a username and a password. Private series stay hidden unless you turn on **Show it private series**, or add `--private`.

## 2. Add it to KOReader

1. Open the top menu, then the magnifying glass, then **OPDS catalog**.
2. Press the menu in the top left corner, then **Add catalog**.
3. Type a name, such as “Ferry”, then the address, username and password. The address starts with `http://` and ends with `/opds`.
4. Press **Save**, then open **Ferry**.

Choose a series, then a chapter. **CBZ** downloads it, so you can read with no network. **Page stream** shows it a page at a time and keeps nothing.

## 3. Let your place follow you

Chapters you download with **CBZ** can keep your place the same in both. You set this up once.

1. Open a chapter, then the top menu, the crossed tools, and **Progress sync**.
2. Press **Custom sync server** and type the same address as before, ending with `/opds`.
3. Press **Register / Login**, type the same username and password, and press **Login**. There’s nothing to register. It says “Logged in to KOReader server”, and means Ferry.
4. Turn on **Automatically keep documents in sync**.

KOReader now sends your page when you close a chapter, and asks Ferry when you open one. If you’re further on in Ferry, it offers to go there. To let it go back too, see **Sync behavior**. The last page marks the chapter as read in Ferry, and nothing KOReader says marks it unread.

- **KOReader has one sync server for everything.** If you use another, this replaces it, and your other books stop syncing there.
- **Only chapters downloaded from Ferry count.** A page stream doesn’t sync, and neither does a file you copied over another way, unless you’ve also downloaded it from Ferry. Leave **Document matching method** on **Binary**.
- **The last one to speak wins.** If KOReader was offline, an older place can arrive late.

## End it

In the app, **⋯ → Read in another app → End**. On the command line, `ferry revoke Kobo ~/Comics`. It stops working at once. Chapters it downloaded stay on the device. If the password got out, end it and make another.

## If it doesn’t work

| What you see | What to do |
|---|---|
| It can’t connect | Check that Ferry is running, and that both are on the same network. Guest Wi-Fi often keeps devices apart |
| It says “Catalog not found” | The password is wrong or has ended. Ferry tells a stranger nothing else. End it and make another |
| It worked yesterday | Your computer may have a new address. Ask your router to always give it the same one, then change the address in KOReader |
| There’s no CBZ button | That chapter isn’t one CBZ file. Use **Page stream** |
| Your place doesn’t follow you | Download the chapter again from Ferry, and check **Progress sync** has Ferry’s address and is logged in |
| A new chapter is missing | Ferry may still be reading it in. Open the list again in a minute |

## Other apps

Any app that reads OPDS 1.2 and sends its password without being asked first should work. We’ve only tested KOReader 2026.07.1, on Android. An app that waits to be asked gets “not found”, because Ferry doesn’t tell strangers it’s there.
