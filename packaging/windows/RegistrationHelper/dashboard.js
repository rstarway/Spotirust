// This script only handles messages from our own popup. No page listeners,
// storage, cross-origin requests, automatic submission or consent clicks.
(() => {
  const redirect = "http://127.0.0.1:8989/login";
  const fields = [
    [/^(appname|applicationname|name|названиеприложения)$/, "Personal music library"],
    [/^(appdescription|description|applicationdescription|описаниеприложения)$/, "My personal desktop music player"],
    [/^(redirecturis?|redirecturls?|redirect|адресаперенаправления)$/, redirect]
  ];
  function kind() {
    if (location.origin !== "https://developer.spotify.com") return "other";
    const path = location.pathname;
    if (/^\/dashboard\/[a-f0-9]{32}(?:\/settings)?\/?$/i.test(path)) return "overview";
    if (/^\/dashboard(?:\/(?:create|create-app|new)?)?\/?$/.test(path)) return "create";
    return "other";
  }
  function matches(field, pattern) {
    const labels = [...(field.labels || [])].map(label => label.textContent);
    return [field.name, field.id, field.getAttribute("aria-label"), ...labels]
      .some(value => value && pattern.test(value.toLowerCase().replace(/[\s_*-]/g, "")));
  }
  function fill() {
    const inputs = [...document.querySelectorAll('input:not([type]),input[type=text],input[type=url],textarea')]
      .filter(el => el.getClientRects().length && !el.disabled && !el.readOnly);
    const targets = fields.map(([pattern]) => inputs.filter(el => matches(el, pattern)));
    // A partial or ambiguous form is safer to complete by hand.
    if (targets.some(list => list.length !== 1)) return "manual";
    const selected = targets.flat();
    if (new Set(selected).size !== fields.length) return "manual";
    const uri = selected[2];
    const newRedirect = !uri.value;
    if (!newRedirect && uri.value !== redirect) return "manual";
    if (!selected.every(el => el.form === uri.form)) return "manual";
    for (const [i, el] of selected.entries()) {
      if (el.value || !el.isConnected) continue;
      const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      Object.getOwnPropertyDescriptor(proto, "value").set.call(el, fields[i][1]);
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    }
    if (!selected.every(el => el.isConnected && el.value.trim()) || uri.value !== redirect) return "manual";
    // Only operate on an unambiguous product checkbox within this form.
    // Never submit the form, accept terms or change an existing selection.
    const form = uri.form;
    if (!form || kind() !== "create") return "filled";
    const products = [...form.querySelectorAll('input[type=checkbox]')].filter(el => {
      const labels = [...(el.labels || [])].map(label => label.textContent.trim());
      return el.form === form && labels.length === 1 && /^web api$/i.test(labels[0])
        && (!el.hasAttribute("aria-label") || /^web api$/i.test(el.getAttribute("aria-label").trim()));
    });
    const [api] = products;
    if (products.length === 1 && !api.checked && !api.indeterminate &&
        api.getClientRects().length && !api.matches(":disabled")) api.click();
    // Require a local row with no other inputs and a non-submitting button.
    if (!newRedirect || kind() !== "create" || !uri.isConnected || uri.value !== redirect) return "filled";
    const row = uri.parentElement;
    if (row === form || row.querySelectorAll("input,textarea,select").length !== 1) return "filled";
    const buttons = row.querySelectorAll("button");
    const add = buttons[0];
    const allowed = /^(add|добавить|add redirect uri)$/i;
    if (buttons.length === 1 && add.form === form && add.type === "button" &&
        !add.matches(":disabled") && add.getClientRects().length &&
        allowed.test(add.textContent.trim()) &&
        (!add.hasAttribute("aria-label") || allowed.test(add.getAttribute("aria-label").trim()))) add.click();
    return "filled";
  }
  chrome.runtime.onMessage.addListener((message, sender, reply) => {
    if (sender.id !== chrome.runtime.id) return;
    const page = kind();
    if (message === "page") return reply(page);
    if (message === "fill" && page === "create") return reply(fill());
    // Extract the public app ID strictly from the address, never DOM credentials.
    if (message === "id" && page === "overview") return reply(location.pathname.split("/")[2]);
    reply("other");
  });
})();
