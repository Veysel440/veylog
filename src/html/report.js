// Search, filters, order, theme and the panel with the details of one group. Everything it needs
// is in the document; the parts of the page that work only with it are shown at the end, when all
// of it has started.
(() => {
  "use strict";
  const byId = (id) => document.getElementById(id);

  // Dark, as the page is without this script. The choice is not stored anywhere.
  const theme = byId("theme");
  const applyTheme = () => {
    document.documentElement.dataset.theme = theme.value;
  };
  theme.addEventListener("change", applyTheme);

  const table = byId("group-table");
  if (table) {
    const body = table.tBodies[0];
    const headers = [...table.tHead.querySelectorAll("th[data-key]")];
    const rows = [...body.rows].map((element, index) => ({
      element,
      index,
      level: element.dataset.level,
      changes: (element.dataset.change ?? "").split(" "),
      matches: true,
      keys: {
        count: Number(element.dataset.count),
        level: Number(element.dataset.level),
        first: Number(element.dataset.first),
        last: Number(element.dataset.last),
      },
      text: null,
    }));
    const search = byId("search");
    const chips = [...document.querySelectorAll(".chips button[aria-pressed]")];
    const reset = byId("reset");
    const shown = byId("shown");
    const noMatch = byId("no-match");
    const more = byId("more");
    const rest = byId("rest");

    // Laying out tens of thousands of rows takes seconds, so this many are listed at first and
    // with every press of the button (style.css hides the others until this script starts). Only
    // the listed rows are in the document; search and order always use all of them.
    const PAGE = 500;
    let limit = PAGE;
    let order = rows;
    let listed = rows;

    // With room for it the details of one group are beside the list, on paper and on a small
    // screen they are in its row. The panel holds a copy of the selected row's texts only.
    const panel = byId("panel");
    const panelBody = byId("panel-body");
    const wide = matchMedia("screen and (min-width: 1200px)");
    let docked = false;
    let selected = null;
    // Chosen by the reader, not because it is the first one in the list
    let chosen = false;
    const add = (parent, tag, text, name = "") => {
      const element = document.createElement(tag);
      // A path or a class breaks after one of its parts, not in the middle of a name
      text.split(/(?<=[/\\])/).forEach((part, at) => {
        if (at > 0) element.append(document.createElement("wbr"));
        element.append(part);
      });
      element.className = name;
      parent.append(element);
    };
    const fill = () => {
      panelBody.replaceChildren();
      byId("panel-empty").hidden = selected !== null;
      for (const button of panel.querySelectorAll(".actions button")) button.hidden = selected === null;
      if (selected === null) return;
      const { cells } = selected.element;
      const badge = document.createElement("p");
      badge.className = cells[1].className;
      badge.append(cells[1].firstElementChild.cloneNode(true));
      panelBody.append(badge);
      // With its placeholders set apart, as in the row
      const code = cells[2].querySelector("code").cloneNode(true);
      code.removeAttribute("class");
      panelBody.append(code);
      let list = document.createElement("dl");
      const fact = (name, value) => {
        const pair = document.createElement("div");
        add(pair, "dt", name);
        add(pair, "dd", value);
        list.append(pair);
      };
      fact(table.tHead.rows[0].cells[0].textContent, cells[0].textContent);
      for (const name of cells[2].querySelectorAll("dt, .known")) {
        if (name.matches("dt")) {
          fact(name.textContent, name.nextElementSibling.textContent);
          continue;
        }
        panelBody.append(list);
        add(panelBody, "h3", name.textContent, "known");
        list = document.createElement("dl");
      }
      panelBody.append(list);
    };
    // The numbers of the timeline by their rows
    const pills = new Map();
    for (const link of document.querySelectorAll(".water a")) pills.set(rows[Number(link.getAttribute("href").slice(2))], link);
    const select = (row, byReader) => {
      chosen = byReader && row !== null;
      if (row === selected) return;
      const mark = (on) => {
        selected.element.classList.toggle("selected", on);
        if (on) selected.element.querySelector("summary").setAttribute("aria-current", "true");
        else selected.element.querySelector("summary").removeAttribute("aria-current");
      };
      if (docked && selected) mark(false);
      if (selected) pills.get(selected)?.classList.remove("on");
      selected = row;
      if (selected) pills.get(selected)?.classList.add("on");
      if (docked && selected) mark(true);
      if (docked) fill();
    };
    // The panel is never about a group that is not in the list
    const checkPanel = () => {
      if (!docked || (selected && listed.includes(selected))) return;
      select(listed[0] ?? null, false);
    };
    // Also in rows that are not listed now
    const opened = new Set();
    const place = (beside) => {
      if (beside === docked) return;
      const row = chosen ? selected : null;
      select(null, false);
      docked = beside;
      document.body.classList.toggle("docked", docked);
      panel.hidden = !docked;
      if (docked) for (const open of [...opened, ...body.querySelectorAll("details[open]")]) open.open = false;
      else if (row) row.element.querySelector("details").open = true;
      select(row, true);
      checkPanel();
    };
    // Enter and Space on a summary are clicks too
    body.addEventListener("click", (event) => {
      const summary = event.target.closest("summary");
      if (!summary) return;
      const element = summary.closest("tr");
      const row = rows.find((row) => row.element === element);
      if (docked) {
        event.preventDefault();
        select(row, true);
      } else if (!summary.parentElement.open) select(row, true);
      else if (row === selected) select(null, false);
    });

    // A number of the timeline and a group named at the top show the group in the list, also one
    // that is filtered out or not listed yet
    document.querySelector("header").addEventListener("click", (event) => {
      const link = event.target.closest('a[href^="#g"]');
      if (!link) return;
      event.preventDefault();
      const row = rows[Number(link.getAttribute("href").slice(2))];
      if (!listed.includes(row)) {
        clear();
        limit = Math.max(PAGE, order.indexOf(row) + 1);
        clearTimeout(timer);
        show();
      }
      const summary = row.element.querySelector("summary");
      if (!docked) summary.parentElement.open = true;
      select(row, true);
      summary.scrollIntoView({ block: "center" });
      summary.focus({ preventScroll: true });
    });

    // From group to group: the arrows in the list, the two buttons of the panel
    const neighbor = (row, step) => listed[listed.indexOf(row) + step];
    body.addEventListener("keydown", (event) => {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (!step || !event.target.matches("summary") || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
      event.preventDefault();
      const element = event.target.closest("tr");
      const row = neighbor(rows.find((one) => one.element === element), step);
      if (!row) return;
      if (docked) select(row, true);
      row.element.querySelector("summary").focus();
    });
    for (const [id, step] of [["previous", -1], ["next", 1]])
      byId(id).addEventListener("click", () => {
        const row = neighbor(selected, step);
        if (!row) return;
        select(row, true);
        row.element.querySelector("summary").scrollIntoView({ block: "nearest" });
      });

    // One group as text, for a chat or an issue
    const asText = (row) => {
      const { cells } = row.element;
      const lines = [`[${cells[1].textContent}] ${cells[2].querySelector("code").textContent}`];
      lines.push(`${table.tHead.rows[0].cells[0].textContent.trim()}: ${cells[0].textContent}`);
      for (const name of cells[2].querySelectorAll("dt")) lines.push(`${name.textContent}: ${name.nextElementSibling.textContent}`);
      return lines.join("\n");
    };
    const copy = async (text) => {
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        // Not every browser lets a page from a file use the clipboard directly
        const area = document.createElement("textarea");
        area.value = text;
        document.body.append(area);
        area.select();
        const done = document.execCommand("copy");
        area.remove();
        if (!done) throw new Error("The text could not be copied");
      }
    };
    // Kept as it is now: the button of the panel can be in the middle of saying "copied"
    const copier = panel.querySelector(".copy").cloneNode(true);
    document.addEventListener("click", async (event) => {
      const button = event.target.closest(".copy");
      if (!button) return;
      const element = button.closest("tr");
      await copy(asText(element ? rows.find((row) => row.element === element) : selected));
      button.focus();
      const [name, done] = button.querySelectorAll("span");
      name.hidden = true;
      done.hidden = false;
      setTimeout(() => {
        name.hidden = false;
        done.hidden = true;
      }, 1600);
    });
    // Without the panel the button is in the opened row
    body.addEventListener(
      "toggle",
      ({ target }) => {
        if (target.open) opened.add(target);
        else opened.delete(target);
        if (target.open && !target.querySelector(".copy")) target.append(copier.cloneNode(true));
      },
      true,
    );

    // The part of the time that is chosen on the timeline, in seconds of the log's own clock
    const chart = document.querySelector(".chart");
    const ends = [byId("from"), byId("to")];
    const chosenTime = byId("chosen-time");
    const span = ends[0] && {
      start: Number(chart.dataset.start),
      length: Number(chart.dataset.length),
      from: 0,
      to: 1,
    };
    const seconds = (key) => {
      const part = (from, to) => Number(String(key).padStart(14, "0").slice(from, to));
      return Date.UTC(part(0, 4), part(4, 6) - 1, part(6, 8), part(8, 10), part(10, 12), part(12, 14)) / 1000;
    };
    const nameOf = (share) => {
      const name = (at) => new Date((span.start + at * span.length) * 1000).toISOString().slice(0, 19).replace("T", " ");
      return name(0).slice(0, 10) === name(1).slice(0, 10) ? name(share).slice(11) : name(share);
    };
    const readTime = () => {
      if (!span) return;
      [span.from, span.to] = ends.map((end) => end.value / end.max);
      const part = span.from > 0 || span.to < 1;
      ends.forEach((end, at) => end.setAttribute("aria-valuetext", nameOf(at === 0 ? span.from : span.to)));
      // Where the drawing has these times: see chart.rs
      chart.style.setProperty("--from", part ? 0.03 + 0.94 * span.from : 0);
      chart.style.setProperty("--to", part ? 0.03 + 0.94 * span.to : 1);
      // The two ends can meet; the one that can still move is on top
      ends[0].classList.toggle("top", span.from > 0.5);
      chosenTime.hidden = !part;
      chosenTime.querySelector("b").textContent = `${nameOf(span.from)} – ${nameOf(span.to)}`;
    };
    const inTime = (row) => {
      if (!span || (span.from === 0 && span.to === 1)) return true;
      row.first ??= seconds(row.keys.first);
      row.last ??= seconds(row.keys.last);
      return row.first <= span.start + span.to * span.length && row.last >= span.start + span.from * span.length;
    };
    if (span) {
      ends.forEach((end, at) =>
        end.addEventListener("input", () => {
          const [from, to] = ends.map((one) => Number(one.value));
          if (from > to) end.value = at === 0 ? to : from;
          readTime();
          clearTimeout(timer);
          timer = setTimeout(filter, 60);
        }),
      );
      // Without dragging: a press on the scale moves the nearer end there
      chart.querySelector(".range").addEventListener("click", (event) => {
        if (event.target !== event.currentTarget) return;
        const box = ends[0].getBoundingClientRect();
        const knob = 20;
        const at = Math.round((200 * (event.clientX - box.left - knob / 2)) / (box.width - knob));
        const value = Math.min(200, Math.max(0, at));
        const near = value < ends[0].value || Math.abs(value - ends[0].value) <= Math.abs(value - ends[1].value);
        ends[near ? 0 : 1].value = value;
        readTime();
        filter();
      });
    }

    // The bar with the filters stays on the screen; what is under it has to know its height
    const deck = document.querySelector(".deck");
    new ResizeObserver(() => {
      document.documentElement.style.setProperty("--deck", `${deck.offsetHeight}px`);
    }).observe(deck);

    // As in the terminal interface: the case of a word does not tell its language, so the four
    // letters I, ı, İ and i are the same one in both languages.
    const fold = (text) => text.replace(/[İı]/g, "i").toLowerCase();
    const textOf = (row) => {
      if (row.text === null) {
        const parts = [...row.element.querySelectorAll(".find")];
        row.text = fold(parts.map((part) => part.textContent).join("\n"));
      }
      return row.text;
    };

    let timer = 0;
    const show = () => {
      const query = fold(search.value.trim());
      const pressed = (name) => chips.filter((chip) => chip.ariaPressed === "true").map((chip) => chip.dataset[name]).filter(Boolean);
      const [levels, changes] = [pressed("level"), pressed("change")];
      let count = 0;
      const next = [];
      for (const row of order) {
        row.matches =
          (levels.length === 0 || levels.includes(row.level)) &&
          (changes.length === 0 || row.changes.some((change) => changes.includes(change))) &&
          inTime(row) &&
          (query === "" || textOf(row).includes(query));
        if (row.matches) count += 1;
        if (row.matches && count <= limit) next.push(row);
      }
      if (next.length !== listed.length || next.some((row, at) => row !== listed[at])) {
        listed = next;
        body.replaceChildren(...listed.map((row) => row.element));
      }
      for (const [row, pill] of pills) pill.classList.toggle("off", !row.matches);
      shown.textContent = String(listed.length);
      noMatch.hidden = count > 0;
      rest.textContent = String(count - limit);
      more.hidden = count <= limit;
      checkPanel();
      // An order the reader chose can be taken back too
      reset.disabled = count === rows.length && query === "" && order === rows;
    };
    const clear = () => {
      search.value = "";
      for (const chip of chips) chip.ariaPressed = "false";
      if (span) [ends[0].value, ends[1].value] = [0, ends[1].max];
      readTime();
    };
    const filter = () => {
      clearTimeout(timer);
      limit = PAGE;
      show();
    };

    const arrange = (next) => {
      order = next;
      filter();
    };
    const mark = (header, direction) => {
      for (const other of headers) other.removeAttribute("aria-sort");
      header.setAttribute("aria-sort", direction);
    };
    const initial = headers.find((header) => header.hasAttribute("aria-sort"));

    for (const header of headers) {
      const button = document.createElement("button");
      button.type = "button";
      button.append(...header.childNodes);
      header.append(button);
      button.addEventListener("click", () => {
        const down = header.getAttribute("aria-sort") !== "descending";
        const sign = down ? -1 : 1;
        const key = header.dataset.key;
        // Equal rows keep the order of the report in both directions
        arrange([...rows].sort((a, b) => sign * (a.keys[key] - b.keys[key]) || a.index - b.index));
        mark(header, down ? "descending" : "ascending");
      });
    }

    search.addEventListener("input", () => {
      clearTimeout(timer);
      timer = setTimeout(filter, 120);
    });
    for (const chip of chips)
      chip.addEventListener("click", () => {
        chip.ariaPressed = String(chip.ariaPressed !== "true");
        filter();
      });
    reset.addEventListener("click", () => {
      clear();
      arrange(rows);
      // No column shows the order by users
      if (initial) mark(initial, "descending");
      else for (const header of headers) header.removeAttribute("aria-sort");
      // The button is off now and would lose the keyboard
      search.focus();
    });
    document.addEventListener("keydown", (event) => {
      if (event.key.toLowerCase() !== "k" || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      event.preventDefault();
      search.focus();
      search.select();
    });
    search.addEventListener("keydown", (event) => {
      if (event.isComposing) return;
      if (event.key === "Escape" && search.value !== "") {
        event.preventDefault();
        search.value = "";
        filter();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        listed[0]?.element.querySelector("summary").focus();
      }
    });
    more.querySelector("button").addEventListener("click", () => {
      const before = listed.length;
      limit += PAGE;
      show();
      // The keyboard goes on from the first new row
      listed[before].element.querySelector("summary").focus();
    });
    // The browser can bring back what was typed before a reload
    readTime();
    filter();
    place(wide.matches);
    wide.addEventListener("change", () => place(wide.matches));
    addEventListener("beforeprint", () => place(false));
    addEventListener("afterprint", () => place(wide.matches));
    table.dataset.ready = "";
  }

  applyTheme();
  for (const element of document.querySelectorAll(".needs-js")) element.hidden = false;
})();
