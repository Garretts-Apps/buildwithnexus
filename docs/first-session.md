# Your first session with Nexus

## Start in a practice folder

Create a folder called Nexus Practice in Documents. Put a copy of a plain
text file there. Use something you would be comfortable sharing with your
model provider. Leave the original elsewhere.

- **Windows** — open the folder in File Explorer, right-click the background
  and choose **Open in Terminal**. Use the PowerShell tab.
- **Mac** — open Terminal, type `cd ` with a space at the end, drag the
  folder from Finder into Terminal and press Enter.
- **Linux** — right-click inside the folder and choose **Open in Terminal**
  if your file manager offers it.

Follow the [installation instructions](../README.md#get-started) once.
Type `bwn` and press Enter. Check the folder shown when the session starts.

## Choose where the AI runs

**On your computer** — install and open [Ollama](https://ollama.com/download).
Type `ollama` in the provider list. Press Enter to use the standard address.
If no models are installed, Nexus offers to download one. This can take
several gigabytes. Wait for the model list and press Enter for the first one.

**Through an online service** — choose the company that issued your API key.
Nexus shows a link to get a key. A chat subscription may not include API
access or credit. Check the price before connecting. Your provider receives
requests, which can include file contents. Paste the key only at the key
question. Keep it out of chat and screenshots.

Type `back` at the model question to change providers. Press Esc to leave
setup. If the connection fails, check that the local app is running or
that the online account has access to the selected model.

Except for Ollama, Nexus sends a short test message to verify the model.
Before it does, Nexus asks “accept this posture?” and shows where the
request goes. Press `y` to send it, `n` to stop or `b` to go back. Before
your first task it asks once more, this time with a short list of what the
session can reach; `d` shows the full list.

## Try one small change

1. Press Enter for permission option 1. Read any folder trust question
   carefully. Project settings can change how Nexus behaves. Leave unfamiliar
   settings disabled. Review the summary of what the session can access.
2. Type `Summarize the text file in this folder. Leave it unchanged.`
3. Try `/build Create summary.txt with three bullet points from that file.`
   Check the proposed filename and contents. Approve only the expected edit.
   If Nexus asks to run a command you don't understand, decline it.
4. Open the file in your usual editor. Use `/undo` to reverse the last
   file edit. Commands and changes outside Nexus may need separate cleanup.

## Leave and return

Type `/exit` in Nexus. From the same folder, use `bwn` for a new conversation
or `bwn continue` to reopen the latest one. Use `bwn setup` to change the
provider and `bwn doctor` to check a connection.

If the terminal cannot find `bwn` after the script install, try
`~/.local/bin/bwn` on Mac or Linux. On Windows, reopen PowerShell or run
`& "$env:LOCALAPPDATA\Programs\bwn\bwn.exe"`. If the full path fails too,
check the installer output for an error before retrying.
