// Search, filter, order, theme and the panel with the details of one group. Everything it needs is in the document; the
// parts of the page that work only with it are shown at the end, when all of it has started.
(() => {
  "use strict";
  const byId = (id) => document.getElementById(id);

  // Without a choice the theme follows the system. The choice is not stored anywhere.
  const theme = byId("theme");
  const applyTheme = () => {
    if (theme.value === "auto") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = theme.value;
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
      keys: {
        count: Number(element.dataset.count),
        level: Number(element.dataset.level),
        first: Number(element.dataset.first),
        last: Number(element.dataset.last),
      },
      text: null,
    }));
    const search = byId("search");
    const level = byId("level");
    const shown = byId("shown");
    const noMatch = byId("no-match");
    const more = byId("more");
    const rest = byId("rest");

    // Laying out tens of thousands of rows takes seconds, so this many are shown at first and
    // with every press of the button (style.css hides the others until this script starts). Search and order always use all of them.
    const PAGE = 500;
    let limit = PAGE;
    let order = rows;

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
      if (selected === null) return;
      const { cells } = selected.element;
      const label = cells[1].firstElementChild;
      add(panelBody, "p", label.textContent, label.className);
      add(panelBody, "code", cells[2].querySelector("code").textContent);
      const list = document.createElement("dl");
      const fact = (name, value) => {
        const pair = document.createElement("div");
        add(pair, "dt", name);
        add(pair, "dd", value);
        list.append(pair);
      };
      fact(table.tHead.rows[0].cells[0].textContent, cells[0].textContent);
      for (const name of cells[2].querySelectorAll("dt"))
        fact(name.textContent, name.nextElementSibling.textContent);
      panelBody.append(list);
    };
    const select = (row, byReader) => {
      chosen = byReader && row !== null;
      if (row === selected) return;
      const mark = (on) => {
        selected.element.classList.toggle("selected", on);
        if (on) selected.element.querySelector("summary").setAttribute("aria-current", "true");
        else selected.element.querySelector("summary").removeAttribute("aria-current");
      };
      if (docked && selected) mark(false);
      selected = row;
      if (docked && selected) mark(true);
      if (docked) fill();
    };
    // The panel is never about a group that is not in the list
    const checkPanel = () => {
      if (!docked || (selected && !selected.element.hidden)) return;
      select(order.find((row) => !row.element.hidden) ?? null, false);
    };
    const place = (beside) => {
      if (beside === docked) return;
      const row = chosen ? selected : null;
      select(null, false);
      docked = beside;
      document.body.classList.toggle("docked", docked);
      panel.hidden = !docked;
      if (docked) for (const open of body.querySelectorAll("details[open]")) open.open = false;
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
      let count = 0;
      for (const row of order) {
        const matches =
          (level.value === "" || row.level === level.value) &&
          (query === "" || textOf(row).includes(query));
        if (matches) count += 1;
        const visible = matches && count <= limit;
        if (row.element.hidden === visible) row.element.hidden = !visible;
      }
      shown.textContent = String(Math.min(count, limit));
      noMatch.hidden = count > 0;
      rest.textContent = String(count - limit);
      more.hidden = count <= limit;
      checkPanel();
    };
    const filter = () => {
      clearTimeout(timer);
      limit = PAGE;
      show();
    };

    const arrange = (next) => {
      order = next;
      // Moving the rows one by one out of the page is slow; they leave it together first
      body.replaceChildren();
      const fragment = document.createDocumentFragment();
      for (const row of order) fragment.append(row.element);
      filter();
      body.append(fragment);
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
    level.addEventListener("change", filter);
    byId("reset").addEventListener("click", () => {
      search.value = "";
      level.value = "";
      arrange(rows);
      mark(initial, "descending");
    });
    more.querySelector("button").addEventListener("click", () => {
      const last = order.findLast((row) => !row.element.hidden);
      limit += PAGE;
      show();
      // The keyboard goes on from the first new row
      const next = order.slice(order.indexOf(last) + 1).find((row) => !row.element.hidden);
      next.element.querySelector("summary").focus();
    });
    // The browser can bring back what was typed before a reload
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
