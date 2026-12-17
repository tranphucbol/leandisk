## Install

Download the `.dmg` below, open it and drag **leandisk** to **Applications**.

leandisk is signed ad hoc, not with an Apple Developer ID (decision 012), so the first time you open
a copy downloaded with a browser, macOS refuses it: "leandisk Not Opened. Apple could not verify
leandisk is free of malware" (older macOS versions say it is damaged or from an unidentified
developer). Press **Done**, not Move to Trash, run this once in Terminal, then open it again:

```sh
xattr -dr com.apple.quarantine /Applications/leandisk.app
```

Then turn on **Full Disk Access** for leandisk in System Settings → Privacy & Security, so a scan
can read every folder.

## Updating

Later versions arrive inside the app: leandisk checks GitHub on launch and every two hours, and
shows **Update** in the title bar when one is out. They need no Terminal line. After an update macOS
may stop honouring Full Disk Access; switch leandisk off and on again in that same list.
