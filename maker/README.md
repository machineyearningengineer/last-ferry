# Make a reading preset

Try a different shelf layout and page order together. A preset is a small JSON file. The temporary browser shelf can open it offline. Your installed Ferry app and your books stay as they are.

## Try one

1. From the temporary shelf, open **Help → Choose reading preset → Save example preset**. You can also use [sample.json](sample.json) directly.
2. Select the file in the same dialog. Check the changes and choose **Apply preset**. The shelf shows spines. Open a book to see two pages in right-to-left order.
3. Return to the shelf and switch to covers. Under **Help**, remove the preset. The page settings go back to their previous values. The shelf keeps your choice of covers.

To build the page from source, run `npm run site` from the repository root with Node 24.8 or later. Open `site/dist/try.html` in a browser. The browser needs no account, package manager or agent.

## Change it

Copy [preset.schema.json](preset.schema.json) beside the example for editor completion. The reader already carries its own copy of the rules. Change the ID, author and licence before sharing. Remove any settings you want to leave alone. For a new version, keep the ID and increase the version number.

These commands use Node alone. Run them from the repository root in a clean checkout.

```sh
node maker/cli.mjs init > my-preset.json
node maker/cli.mjs check my-preset.json
node maker/cli.mjs preview my-preset.json
node maker/cli.mjs test my-preset.json
node maker/cli.mjs diff my-preset.json maker/sample.json
```

Preview shows the changes on a sample shelf. Test applies and removes the preset on all eight combinations of settings. Diff takes the new file first and compares two versions with the same ID. To rehearse an update, apply the old version in the browser, then choose **Replace reading preset** in Help. Review the changes before applying. Closing the dialog keeps the previous version. Removing a replacement restores the original settings, keeping your manual edits. Reopen the old file to use it again.

## Share and verify

The JSON file is the whole package. Keep a separate copy of the lock from someone you trust. To write one and check it locally, run the following commands.

```sh
node maker/cli.mjs lock my-preset.json > my-preset.lock
node maker/cli.mjs verify my-preset.json my-preset.lock
```

Verification checks the exact bytes, including spaces, against the supplied lock. A match cannot establish who wrote a file or whether its licence is accurate. The browser checks the format and asks you to review the settings. It does not check a lock or install updates. Reset or leave the page to clear the temporary shelf. Files you saved stay on your device.

## Optional editor tools

Point a local MCP client at the maker server using absolute paths. Replace both example paths. The editor may have its own rules for sending data to a model. Use only example files until you have checked those rules.

```json
{
  "mcpServers": {
    "ferry-maker": {
      "command": "/path/to/node",
      "args": ["/path/to/last-ferry/maker/mcp.mjs"]
    }
  }
}
```

In Zed, use `context_servers` in place of `mcpServers`.

The server accepts JSON text over standard input. It has no tool for opening a path, calling a shell, accessing a library, installing or publishing. Ask for a preview of the sample. The response should list three changes. Run `node --test maker/*.test.mjs` for the connection and compatibility tests.

## Compatibility

Contract 1 is experimental. It works with the temporary browser shelf, the local CLI and the maker MCP server. Native apps and server connections do not consume these presets. Future incompatible behavior needs another contract. The reader rejects unknown required features and lists skipped optional ones. See the [schema](preset.schema.json) for field limits and the [reference](reference.md) for operations and errors.
