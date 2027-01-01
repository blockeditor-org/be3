# The dictionary is be3's own

"Look Up" in the menu of every text answers from a dictionary that comes with be3: Open English
WordNet's 2025 edition (https://en-word.net, CC BY 4.0, and WordNet's own licence for what it is made
from), which `be-tool-dictionary` makes into one file in the build and every build stages once, beside the
apps (projects/be3/guides/apps/host_services.md). The credit its licences ask for stands under each answer.

It is the same on every platform, works without a network and sends nothing anywhere. On the web the page
downloads the file whole at the first word looked up, so no server learns the word, and its service worker
keeps it.

An app asks its host, and the root answers, rather than each app carrying the file as data of its own: one copy is
shipped and read, and an app reads only its own data.

## Rejected

- **The platform's own dictionary.** Linux, the PineNote, Windows and the web have none to ask, so ours is needed in
  any case. Android's "define" hands the word to another program, which sends it on. macOS' would be a second
  look and a second way, which the VMs agents run in cannot test.
- **A dictionary on the network.** A looked up word would leave the device, and reading offline would have none.
- **Other languages now.** They would be files of the same form, from Wiktionary (CC BY-SA), once somebody asks. A
  word the English one lacks says that the English dictionary lacks it.
