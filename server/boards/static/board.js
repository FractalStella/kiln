// Shows a shared board and keeps it up to date. Every word of the board goes in as text, never as HTML.
"use strict";
(() => {
  const EVERY = 20000;
  const here = location.pathname.replace(/\/$/, "");
  const byId = (id) => document.getElementById(id);
  const columns = byId("columns");
  const sheet = byId("card");
  let tag = "";
  let board = null;
  let open = null;

  const make = (kind, name, words) => {
    const e = document.createElement(kind);
    if (name) e.className = name;
    if (words !== undefined) e.textContent = words;
    return e;
  };
  const rgb = (c) => `rgb(${c.join(",")})`;
  const day = (d) => {
    const at = new Date(`${d}T00:00:00`);
    return isNaN(at) ? d : at.toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
  };
  const days = (c) => [c.start, c.due].filter(Boolean).map(day).join(" to ");
  const picture = (sha, words) => {
    const img = make("img");
    img.src = `${here}/img/${sha}.jpg`;
    img.alt = words;
    img.loading = "lazy";
    return img;
  };
  const shown = (c) => (c.pictures || []).filter((p) => board.there.includes(p));

  const labels = (c) => {
    const row = make("ul", "labels");
    for (const n of c.labels || []) {
      const [name, colour] = board.labels[n];
      const chip = make("li", "", name);
      const dot = make("i");
      dot.style.background = rgb(colour);
      chip.prepend(dot);
      row.append(chip);
    }
    return row;
  };
  const facts = (c) => {
    const steps = c.steps || [];
    return [days(c), c.who, steps.length ? `${steps.filter((s) => s[0]).length} of ${steps.length} steps` : ""].filter(Boolean);
  };
  const more = (c) => c.text || c.steps || c.comments || shown(c).length;

  const card = (c, at) => {
    const box = make(more(c) ? "button" : "div", "card");
    const pics = shown(c);
    if (pics.length) box.append(picture(pics[0], ""));
    box.append(make("span", "title", c.title));
    if (c.labels) box.append(labels(c));
    const said = facts(c);
    if (said.length) box.append(make("span", "facts", said.join(" · ")));
    if (more(c)) {
      box.type = "button";
      // On a phone nothing else tells a card that opens from one that does not.
      box.append(make("span", "opens", "Details"));
      box.dataset.at = at;
      box.addEventListener("click", () => show(at));
    }
    return box;
  };

  const find = (at) => {
    const [x, y] = at.split("-").map(Number);
    return board.columns[x]?.cards[y];
  };
  const fill = (c) => {
    const head = make("header");
    const title = make("h2", "", c.title);
    title.id = "card-title";
    const close = make("button", "close", "Close");
    close.type = "button";
    close.addEventListener("click", () => sheet.close());
    head.append(title, close);
    const body = make("div", "body");
    if (c.labels) body.append(labels(c));
    const said = facts(c);
    if (said.length) body.append(make("p", "facts", said.join(" · ")));
    if (c.text) body.append(make("p", "words", c.text));
    if (c.steps) {
      const list = make("ul", "steps");
      for (const [done, words] of c.steps) {
        const row = make("li", done ? "done" : "", words);
        row.prepend(make("span", "", done ? "Done: " : "To do: "));
        list.append(row);
      }
      body.append(list);
    }
    for (const sha of shown(c)) body.append(picture(sha, `Picture of ${c.title}`));
    if (c.comments) {
      body.append(make("h3", "", "Comments"));
      for (const n of c.comments) {
        if (n.date) body.append(make("p", "facts", day(n.date)));
        body.append(make("p", "words", n.text));
      }
    }
    sheet.replaceChildren(head, body);
  };
  const show = (at) => {
    open = at;
    fill(find(at));
    sheet.showModal();
  };
  sheet.addEventListener("close", () => (open = null));
  sheet.addEventListener("click", (e) => e.target === sheet && sheet.close());

  const draw = () => {
    document.title = board.name;
    byId("name").textContent = board.name;
    byId("updated").textContent = `Updated ${new Date(board.updated * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`;
    // Drawn anew, each list stays where the visitor scrolled it and the keyboard where it was.
    const tops = [...columns.querySelectorAll(".cards")].map((l) => l.scrollTop);
    const [left, focus] = [columns.scrollLeft, document.activeElement?.dataset?.at];
    columns.replaceChildren(
      ...board.columns.map((col, x) => {
        const box = make("section");
        const head = make("h2", "", col.name);
        const dot = make("i");
        dot.style.background = rgb(col.color);
        head.prepend(dot);
        head.append(make("span", "count", String(col.cards.length)));
        const list = make("div", "cards");
        list.append(...col.cards.map((c, y) => card(c, `${x}-${y}`)));
        box.append(head, list);
        return box;
      }),
    );
    columns.querySelectorAll(".cards").forEach((l, i) => (l.scrollTop = tops[i] || 0));
    columns.scrollLeft = left;
    if (focus) columns.querySelector(`[data-at="${focus}"]`)?.focus({ preventScroll: true });
    // The card that is open may have moved or gone.
    if (open !== null) {
      const title = byId("card-title")?.textContent;
      const c = find(open);
      if (c && c.title === title) fill(c);
      else sheet.close();
    }
  };

  const gone = (words) => {
    if (sheet.open) sheet.close();
    byId("updated").textContent = "";
    byId("name").textContent = words;
    columns.replaceChildren();
    board = null;
    tag = "";
  };
  const waiting = (words) => {
    if (!board) byId("updated").textContent = words;
  };
  const look = async () => {
    try {
      const got = await fetch(`${here}/data.json`, { cache: "no-store", headers: tag ? { "If-None-Match": tag } : {} });
      if (got.status === 404 || got.status === 410) return gone("This board is no longer shared");
      if (!got.ok) return waiting("Couldn't load this board. Trying again…");
      board = await got.json();
      tag = got.headers.get("ETag") || "";
      draw();
    } catch {
      // Offline, or the server is starting again: what is shown stays, and the next look tries again.
      waiting("Couldn't load this board. Trying again…");
    }
  };
  waiting("Loading…");
  look();
  setInterval(() => document.hidden || look(), EVERY);
  document.addEventListener("visibilitychange", () => document.hidden || look());
})();
