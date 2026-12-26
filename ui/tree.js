"use strict";
const pictures = {
  all: '<path fill="#f3ce61" stroke="#997a35" stroke-width=".6" d="M1 4h3l1-2h5l1 2h3v9H1z"/><path fill="#fffdbb" d="M2 5h11v7H2z"/><path stroke="#b8994e" stroke-width=".6" fill="#ffef90" d="M1 13l4-7h11l-4 7z"/><path stroke="#fffde1" d="M5 7h10"/>',
  pending:
    '<path d="M10 3h4v6h2l-4 5-5-5h3z" fill="#69bd18" stroke="#377c08" stroke-width=".6"/><path stroke="#b6f93d" d="M11 4v6"/>',
  finished:
    '<path d="m6 10 3 3 6-7" stroke-width="2.4" stroke="#3276bd" fill="none"/><path d="m6 9 3 3 6-7" stroke="#64abff" fill="none"/>',
  grab: '<circle cx="11" cy="10" r="5" fill="#087ec3"/><path d="M8 10h6a3 3 0 1 0-1 2" stroke="white" stroke-width="1.5" fill="none"/><path d="M5 15Q3 10 13 5Q17 4 14 8" stroke="#2eaade" fill="none"/>',
  queues:
    '<g stroke="#c6a557" stroke-width=".7" fill="#fffcb9"><path d="M1 4h3l1-2h4l2 2h1v7H1z"/><path d="M3 6h3l1-2h4l2 2h1v7H3z"/><path d="M5 8h3l1-2h3l2 2h1.5v6.5H5z"/></g>',
  document:
    '<path d="M3 2h7l3 3v9H3z" fill="#fafbff" stroke="#b6bdd5" stroke-width=".7"/><path d="M10 2v3h3" stroke="#97a4b9" fill="#dbe5f6"/><path d="M4 13h8" stroke="#e0e6f4"/>',
  music:
    '<path fill="#2488c8" d="M6 4l8-2v10h-1V6L7 7v6H6z"/><path stroke="#69ceff" d="M6 4l8-2"/><ellipse fill="#3286c2" cx="4.5" cy="12.5" rx="2.6" ry="1.9"/><ellipse fill="#3286c2" cx="11.5" cy="11.5" rx="2.6" ry="1.9"/>',
  program:
    '<path fill="#c1c6de" d="M1 3h14v10H1z"/><path fill="#fcfcff" d="M2 6h12v6H2z"/><path fill="#696bae" d="M2 4h12v2H2z"/><path stroke="white" d="M11 5h1m1 0h1"/>',
  video:
    '<path fill="#8f9aac" d="M2 2h12v12H2z"/><path fill="#4a5573" d="M3 2h10v12H3z"/><path fill="#4d97c8" d="M5 3h6v4H5zm0 5h6v5H5z"/><path d="M3 3v11m10-11v11" stroke-dasharray="1 1" stroke="#edf9ff"/><path stroke="#79c9e8" d="M5 3h6M5 8h6"/>',
  image:
    '<path fill="#f7fcff" d="M1 3h14v10H1z"/><path fill="#58a565" d="M2 12l5-6 3 4 2-2 2 4z"/><circle fill="#ffc448" cx="11" cy="6" r="2"/>',
};
pictures.archive =
  pictures.document +
  '<path stroke="#df9b32" stroke-width="3" d="M7 2v12"/><path stroke="#885323" stroke-dasharray="1 1" d="M7 2v11"/><path fill="#be7733" d="M6 8h3v4H6z"/><path fill="#fff9cc" d="M7 9h1v2H7z"/>';
const picture = (k) => {
  const overlay = ["grab", "finished", "pending"].includes(k);
  return `<svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">${overlay ? pictures.all : ""}${pictures[k === "queue" ? "queues" : k] || pictures.document}</svg>`;
};
function categoryTree() {
  const names = [
    ...cats,
    ...categories()
      .map(([k]) => k)
      .filter((c) => !cats.includes(c) && (c.startsWith("@") || lib.jobs.some((j) => j.category === c))),
  ];
  const rows = [];
  for (const rootKey of ["all", "pending", "finished", "grab", "queues"]) {
    const children =
      rootKey === "queues"
        ? lib.queues.map((q) => ["q:" + q.id, qname(q), "queue"])
        : rootKey === "grab"
          ? []
          : names.map((c) => [rootKey + ":" + c, labelCategory(c), c]);
    const expanded = opened.has(rootKey),
      branch = children.length > 0;
    function row(key, title, kind, index = -1) {
      const nested = index >= 0;
      const toggle = branch
        ? `<button class="twist" tabindex="-1" data-twist="${rootKey}" aria-label="${esc(title)}"><svg width="9" height="9" viewBox="0 0 9 9"><path d="${expanded ? "M1 3l3.5 3.5L8 3" : "M3 1l3.5 3.5L3 8"}" fill="none" stroke="currentColor" stroke-width="1.35"/></svg></button>`
        : '<span class="twist"></span>';
      rows.push(
        `<div role="none" class="node ${nested ? "child" : ""} ${index === children.length - 1 ? "last" : ""}">${nested ? "" : toggle}<button role="treeitem" class="label" tabindex="-1" aria-level="${nested ? 2 : 1}" aria-selected="false" ${!nested && branch ? 'aria-expanded="' + expanded + '"' : ""} data-parent="${rootKey}" data-nav="${esc(key)}" title="${esc(title)}"><span class="mini">${picture(kind)}</span><bdi>${esc(title)}</bdi></button></div>`,
      );
    }
    row(rootKey, t(rootKey), rootKey);
    if (expanded) children.forEach((v, i) => row(...v, i));
  }
  const tree = $("tree"),
    focus = tree.contains(document.activeElement);
  replace(tree, rows.join(""));
  // Keep the clicked node alive between the two clicks of a native double click.
  for (const node of tree.querySelectorAll("[data-nav]")) {
    const on = node.dataset.nav === filter;
    node.classList.toggle("current", on);
    node.tabIndex = on ? 0 : -1;
    node.setAttribute("aria-selected", String(on));
  }
  const current = tree.querySelector(".current") || tree.querySelector("[data-nav]");
  if (current) current.tabIndex = 0;
  if (focus) current?.focus({ preventScroll: true });
}
function treeKeys(e) {
  const b = e.target.closest("[data-nav]");
  if (!b) return;
  const list = [...$("tree").querySelectorAll("[data-nav]")],
    index = list.indexOf(b);
  const parent = b.dataset.parent,
    child = parent !== b.dataset.nav;
  let next;
  switch (e.key) {
    case "ArrowUp":
      next = list[index - 1];
      break;
    case "ArrowDown":
      next = list[index + 1];
      break;
    case "Home":
      next = list[0];
      break;
    case "End":
      next = list.at(-1);
      break;
    case "ArrowLeft":
      if (child) next = list.find((n) => n.dataset.nav === parent);
      else opened.delete(parent);
      break;
    case "ArrowRight":
      if (!child && parent !== "grab") {
        if (opened.has(parent)) next = list[index + 1];
        else opened.add(parent);
      }
      break;
    case "Enter":
    case " ":
      b.click();
      break;
    default:
      return;
  }
  e.preventDefault();
  e.stopPropagation();
  if (next) {
    next.focus();
    next.click();
  } else mainView();
}
