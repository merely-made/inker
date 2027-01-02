((page, left, top, fields) => {
  const here = () => location.href.split("#")[0] === page;
  const report = { restored: 0, kept: 0, missing: 0, scrolled: false };
  if (!here()) return { ...report, missing: fields.length };

  const skipped = ["hidden", "password", "file", "submit", "button", "reset", "image"];
  const kindOf = (e) => {
    if (e instanceof HTMLTextAreaElement) return "text";
    if (e instanceof HTMLSelectElement) return "selected";
    if (!(e instanceof HTMLInputElement) || skipped.includes(e.type)) return null;
    return e.type === "checkbox" || e.type === "radio" ? "checked" : "text";
  };
  const find = ({ key, nth, value }) => {
    const kind = Object.keys(value)[0];
    const named = "name" in key
      ? [...document.getElementsByName(key.name)]
      : [...document.querySelectorAll("#" + CSS.escape(key.id))].filter((e) => !e.getAttribute("name"));
    return named.filter((e) => kindOf(e) === kind)[nth];
  };
  // A page's own script may watch the property, so this goes through the prototype.
  const assign = (e, name, value) => {
    const proto = Object.getPrototypeOf(e);
    Object.getOwnPropertyDescriptor(proto, name).set.call(e, value);
  };
  const announce = (e) => {
    e.dispatchEvent(new Event("input", { bubbles: true }));
    e.dispatchEvent(new Event("change", { bubbles: true }));
  };
  // Says whether the value went in. A text or check box that already changed here keeps its value.
  const fill = (e, { text, checked, selected }) => {
    if (e.disabled) return false;
    if (text !== undefined) {
      if (e.value !== e.defaultValue || e.readOnly) return false;
      assign(e, "value", text);
    } else if (checked !== undefined) {
      if (e.checked !== e.defaultChecked) return false;
      if (e.checked !== checked) e.click();
      return e.checked === checked;
    } else {
      [...e.options].forEach((option) => { option.selected = selected.includes(option.value); });
    }
    announce(e);
    return true;
  };

  let waiting = fields;
  let scrolled = !left && !top;
  const attempt = () => {
    waiting = waiting.filter((field) => {
      const e = find(field);
      if (!e) return true;
      report[fill(e, field.value) ? "restored" : "kept"] += 1;
      return false;
    });
    if (!scrolled) {
      scrollTo({ left, top, behavior: "instant" });
      scrolled = Math.abs(scrollY - top) < 2;
    }
  };
  attempt();
  report.missing = waiting.length;
  report.scrolled = scrolled;

  // Pages that build themselves late get five seconds, unless the person starts using them.
  const signs = ["pointerdown", "wheel", "keydown", "touchstart"];
  let tries = 50;
  const stop = (event) => { if (event.isTrusted) tries = 0; };
  signs.forEach((sign) => addEventListener(sign, stop, { capture: true, passive: true }));
  const again = () => {
    if (tries > 0 && here() && (waiting.length || !scrolled)) {
      tries -= 1;
      attempt();
      setTimeout(again, 100);
    } else {
      signs.forEach((sign) => removeEventListener(sign, stop, { capture: true }));
    }
  };
  setTimeout(again, 100);
  return report;
})
