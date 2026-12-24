// Runs in a CDP isolated world, in the approved top-level document only.
// Only status codes cross back to Rust. Keep the last validation and the
// single possible click in one synchronous JavaScript task.
pub(super) const INSTALL: &str = r#"
target => {
  if (window !== top || location.href !== target) return;
  let interrupted = false, attempted = false, filling = false, possibleSubmit = false;
  const all = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const visible = el => el.checkVisibility({opacityProperty:true, visibilityProperty:true})
    && el.getClientRects().length && !el.closest('[inert],[aria-hidden=true]');
  const challenge = `input[type=password],input[autocomplete*="one-time-code" i],
    input[autocomplete*="password" i],iframe[src*="captcha" i],iframe[src*="challenges.cloudflare" i],
    iframe[title*="captcha" i],[data-sitekey],#challenge-form,[class*="captcha" i],
    [id*="captcha" i],[name*="captcha" i],[name*="turnstile" i],dialog[open],[aria-modal=true],
    input[autocomplete=username],input[name=otp i],form[action*="/login" i],form[action*="/signin" i]`;
  const resume = `input[type=file]:is(#resume,#resume-upload-input,[name=resume],
    #_systemfield_resume,[name=_systemfield_resume])`;
  const fields = {
    first: 'input#first_name,input[name=first_name]',
    last: 'input#last_name,input[name=last_name]',
    full: 'input[name=name],input#_systemfield_name,input[name=_systemfield_name]',
    email: 'input[type=email],input#email,input[name=email],input#_systemfield_email,input[name=_systemfield_email]',
    phone: 'input#phone,input[name=phone],input#_systemfield_phone,input[name=_systemfield_phone]'
  };
  const submitText = /^(submit application|submit my application|bewerbung (absenden|senden))$/i;
  const success = /^(thank you for applying|thanks for applying|application submitted|your application has been (submitted|received)|we['’]ve received your application|vielen dank für (deine|ihre) bewerbung)[.! ]*$/i;
  const label = el => (el.innerText || el.value || '').trim().replace(/\s+/g,' ');
  // Listen from document creation, including before the first inspection.
  for (const event of ['pointerdown', 'keydown', 'pagehide', 'popstate', 'hashchange']) {
    window.addEventListener(event, () => { interrupted = true }, true);
  }
  window.addEventListener('submit', () => { if (!attempted) possibleSubmit = true }, true);
  window.addEventListener('click', event => {
    if (attempted) return;
    interrupted = true;
    const button = event.target.closest?.('button,input[type=submit],[role=button]');
    if (button && (button.type === 'submit' || submitText.test(label(button)))) possibleSubmit = true;
  }, true);
  const receipts = () => all('h1,h2,h3,[role=heading],[role=status]').filter(e => visible(e) && success.test(label(e)));
  const buttons = () => all('button,input[type=submit],[role=button]').filter(e => visible(e) && submitText.test(label(e)));
  const blocked = () => interrupted || possibleSubmit || location.href !== target || document.URL !== target
    || document.visibilityState !== 'visible' || !!document.querySelector(challenge);
  const disabled = el => el.matches(':disabled') || !!el.closest('[aria-disabled=true],[inert]');
  let container, form, upload, file, inputs, expected, heading;

  function scope() {
    if (blocked() || receipts().length || document.querySelector('base[target]')) return false;
    const files = all(resume);
    if (files.length !== 1) return false;
    const control = files[0], owner = control.form;
    const root = owner || (location.hostname === 'jobs.ashbyhq.com' && control.closest('[role=tabpanel]'));
    if (!root || !visible(root) || !root.contains(control) || disabled(control) || control.multiple
        || root.querySelector('[formaction],[formtarget],[formmethod],[formnovalidate],iframe')
        || (owner && (owner.action !== target || owner.target && owner.target !== '_self'))) return false;
    if (container) return container === root && upload === control && form === owner;
    container = root; upload = control; form = owner;
    return true;
  }
  function inspect() {
    if (blocked() || receipts().length) return 'manual';
    if (document.readyState !== 'complete' || !document.querySelector(resume)) return 'wait';
    if (!scope() || upload.files.length) return 'manual';
    inputs = {};
    for (const [key, selector] of Object.entries(fields)) {
      const found = all(selector, container);
      if (!found.length) continue;
      const el = found[0];
      if (found.length !== 1 || Object.values(inputs).includes(el) || el.form !== form ||
          !visible(el) || disabled(el) || el.readOnly || !['text','email','tel'].includes(el.type)) return 'manual';
      inputs[key] = el;
    }
    const {first,last,full,email} = inputs;
    if (!email || !(full ? !first && !last : first && last)) return 'manual';
    heading = all('h1').filter(visible).map(label);
    return 'ready';
  }
  const intact = () => scope() && all('h1').filter(visible).map(label).join('\n') === heading.join('\n')
    && Object.entries(inputs).every(([key,el]) => {
    const current = all(fields[key], container);
    return current.length === 1 && current[0] === el && el.form === form && visible(el)
      && !disabled(el) && !el.readOnly && ['text','email','tel'].includes(el.type);
  });
  const matches = () => intact() && Object.entries(inputs).every(([key,el]) => el.value === expected[key])
    && upload.files.length === 1 && upload.files[0] === file;
  function change(el) {
    el.dispatchEvent(new Event('input', {bubbles:true}));
    if (intact()) el.dispatchEvent(new Event('change', {bubbles:true}));
  }
  function fill(arg) {
    if (!arg.title || heading.length !== 1 || heading[0] !== arg.title.trim().replace(/\s+/g,' ')) return 'manual';
    if (filling || !intact() || upload.files.length || !arg.first || !arg.last || !arg.email) return 'manual';
    filling = true;
    expected = {first:arg.first, last:arg.last, full:arg.first+' '+arg.last, email:arg.email, phone:arg.phone};
    for (const [key,el] of Object.entries(inputs)) {
      if (el.value && el.value !== expected[key]) return 'manual';
    }
    for (const [key,el] of Object.entries(inputs)) {
      if (!intact() || upload.files.length) return 'manual';
      if (!el.value && expected[key]) {
        el.value = expected[key];
        change(el);
      }
      if (el.value !== expected[key]) return 'manual';
    }
    if (!intact() || upload.files.length) return 'manual';
    const bytes = new Uint8Array(arg.data.length);
    for (let i=0; i<bytes.length; ++i) bytes[i] = arg.data.charCodeAt(i);
    file = new File([bytes],arg.name,{type:arg.mime});
    const transfer = new DataTransfer();
    transfer.items.add(file);
    upload.files = transfer.files;
    change(upload);
    return matches() ? 'filled' : 'manual';
  }
  function submit() {
    if (attempted || !matches() || heading.length !== 1 || !heading[0]) return 'manual';
    const candidates = buttons();
    if (candidates.length !== 1) return 'manual';
    const button = candidates[0];
    if (!button.matches('button,input[type=submit]') || !container.contains(button)
        || button.form !== form || disabled(button) || button.type === 'reset'
        || (form && (form.method !== 'post' || form.noValidate))) return 'manual';
    button.scrollIntoView({block:'center',behavior:'instant'});
    const rect = button.getBoundingClientRect();
    const topmost = document.elementFromPoint(rect.left + rect.width/2,rect.top + rect.height/2);
    if (!button.contains(topmost) || !matches() || !visible(button) || disabled(button)
        || !submitText.test(label(button)) || !container.contains(button) || button.form !== form) return 'manual';
    if (container.querySelector(`[aria-invalid=true],[aria-busy=true],[role=alert]:not(:empty),[role=combobox],
        [role=checkbox],[role=radio],[role=textbox],[role=searchbox],[role=listbox],[role=switch],[role=slider],
        [role=spinbutton],[contenteditable]:not([contenteditable=false i])`)) return 'manual';
    // Shadow trees and custom elements can hold questions that no selector sees.
    if (all('*', container).some(el => el.shadowRoot || el.localName.includes('-'))) return 'manual';
    const allowed = new Set([upload,button,...Object.values(inputs)]);
    const controls = new Set(all('input,select,textarea,button,[role=button]', container));
    if (form) for (const el of form.elements) controls.add(el);
    for (const el of controls) {
      if (el.type === 'hidden' || el.tagName === 'FIELDSET') continue;
      if (!allowed.has(el) || (el.validity && !el.validity.valid)
          || (el !== button && el !== upload && !el.value.trim())) return 'manual';
    }
    attempted = true;
    button.click();
    return 'clicked';
  }
  globalThis.jobfinderForm = (op,arg) => {
    if (possibleSubmit) return 'unclear';
    switch(op) {
      case 'inspect': return inspect();
      case 'fill': {
        const status = fill(arg);
        return possibleSubmit ? 'unclear' : status;
      }
      case 'check': return matches() ? 'filled' : 'manual';
      case 'submit': return submit();
      case 'receipt':
        if (!attempted || blocked()) return 'unclear';
        if (receipts().length === 1 && !buttons().length && !document.querySelector(resume)
            && !container.isConnected && !document.querySelector('[aria-invalid=true],[role=alert]:not(:empty)')) return 'confirmed';
        return 'wait';
      default: return 'manual';
    }
  };
}
"#;
