# Team

src/project/team.rs (team.json in the data folder); src/modules/team/tabs/team.rs with team/{table,person,docks}.rs; who you are on this computer is also in Settings > This computer (src/modules/settings/tabs/customize/computer.rs).

- The list is called People by its count ("4 people"); Add person is the only add button. A new person is a draft until something is typed.
- You are followed as a person, not by name (`TeamTab::you`), as two people can have the same name while one is typed. A change of your own name, e-mail or GitHub name also becomes who you are on this computer (`team::set_identity`), so commits carry it.
- A team.json that cannot be read is never saved over from here: the screen says why and what to do, the editing is grey, and the list comes back once the file can be read.
- "Can open the project" takes the address from the project's data, read every 20 seconds. Without push rights GitHub does not list who has access; then the panel shows who committed and says so.
- Open cards are cards of Board only, not TODO comments. A card past its last day says "3 days late" in red.
- The people are a table in the work area (what each is doing, Today, last commit, open cards), with "Find a person" in the bar (name, role, e-mail, GitHub). The chosen person (right), "Who is free" and "Can open the project" (below, side by side) are panels on ui::dock::host.
- Who is free (team/free.rs): four weeks from a Monday. A day is not free when an open card of the person is dated over it (start to due; one date is that day). Kiln keeps no days off or working days, so nothing else is counted. Needs a project.
- The list is read again whenever it changes elsewhere (Settings, Home).

## Changes from the 2026-11-29 sweeps

- Card 241: You can link yourself to an account.
- Source: the owner's board cards of 2026-11-30. Lines from that list were not re-checked against the code; verify before relying on one. Checked 2026-12-05: still true.

- 2026-12-01: now a panel over the current work (Settings menu / top bar), not a wall module.
- 2026-12-23: a tab like other modules again (UI plan 3.4).
- 2026-12-14 (redesign step 17, branch claude/redesign-step17): People list and person page on the shared panel frame (crate::ui::dock::show: People with Add person in the footer, the person's name as the tab with Remove from the team in the footer); cards they own show their Board state (Board's STATES, shown as a chip in the state colour); "This is me" is a quiet button, not orange. Not built from the mockup M-Team.png: Roles tab, Workload, Usually free days (no data for it), the GitHub people and contacts column, the Linked to GitHub box.

- With nobody in the team the empty screen shows the people icon (`theme::state_card` with "team").
