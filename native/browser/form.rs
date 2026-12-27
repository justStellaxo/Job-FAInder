// Runs in a CDP isolated world, in the approved top-level document only.
// Status codes and the labels of open questions cross back to Rust, never form values.
//
// Two paths share the page. `strict` holds only for a form that contains nothing but the
// known fields and was never touched by anyone else; submitting needs it from the first look
// to the click. Every other form gets its known fields filled in and is left to the user.
// Keep the last validation and the single possible click in one synchronous JavaScript task.
pub(super) const INSTALL: &str = r#"
(target, approvedTitle) => {
  if (window !== top || location.href !== target) return;
  let interrupted = false, attempted = false, filling = false, possibleSubmit = false;
  let strict = false, tainted = false, submitted = false, submitter;
  const all = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const visible = el => el.checkVisibility({opacityProperty:true, visibilityProperty:true})
    && el.getClientRects().length && !el.closest('[inert],[aria-hidden=true]');
  const login = `input[type=password],input[autocomplete*="one-time-code" i],
    input[autocomplete*="password" i],input[autocomplete=username],input[name=otp i],
    form[action*="/login" i],form[action*="/signin" i]`;
  const captcha = `iframe[src*="captcha" i],iframe[src*="challenges.cloudflare" i],
    iframe[title*="captcha" i],[data-sitekey],#challenge-form,[class*="captcha" i],
    [id*="captcha" i],[name*="captcha" i],[name*="turnstile" i]`;
  const challenge = `${login},${captcha},dialog[open],[aria-modal=true]`;
  const resume = `input[type=file]:is(#resume,#resume-upload-input,[name=resume],
    #_systemfield_resume,[name=_systemfield_resume])`;
  const fields = {
    first: 'input#first_name,input[name=first_name]',
    last: 'input#last_name,input[name=last_name]',
    full: 'input[name=name],input#_systemfield_name,input[name=_systemfield_name]',
    email: 'input#email,input[name=email],input#_systemfield_email,input[name=_systemfield_email]',
    phone: 'input#phone,input[name=phone],input#_systemfield_phone,input[name=_systemfield_phone]'
  };
  const names = {first:'Vorname', last:'Nachname', full:'Name', email:'E-Mail', phone:'Telefon'};
  // A contact field for the referrer or another person is not an applicant field.
  const otherPerson = /referr|reference|referenz|empfehl|headhun|recruit|rekrut|emergency|notfall|parent|guardian|supervisor|vorgesetzt|previous employer|arbeitgeber|manager|another person/i;
  const personal = el => !otherPerson.test([el.name,el.id,el.placeholder,el.getAttribute('aria-label'),question(el)].join(' '));
  const consent = () => /einwillig|einverstanden|einverständnis|stimme (?:ich )?(?:zu|der|den|dem|dies)|akzeptier|talent[\s-]*pool|newsletter|marketing|(?:i|you) (?:agree|accept)|consent|opt[- ]?in|subscribe/i.test(tidy(document.body.innerText));
  const submitText = /^(submit application|submit my application|bewerbung (absenden|senden))$/i;
  const success = /^(thank you for applying|thanks for applying|application submitted|your application has been (submitted|received)|we['’]ve received your application|vielen dank für (deine|ihre) bewerbung)[.!]?$/i;
  const named = /^(?:(?:thank you|thanks) for applying to |vielen dank für (?:deine|ihre) bewerbung bei )(.+)$/i;
  const tidy = text => (text || '').trim().replace(/\s+/g,' ');
  const label = el => tidy(el.innerText || el.value);
  // A URL may be reused. Compare before accepting personal data and again
  // between events, including the path for forms with additional questions.
  const postingHeadings = () => all('h1,[role=heading][aria-level="1"],.posting-headline h2').filter(visible);
  function samePosting() {
    if (approvedTitle === null) return true;
    const titles = postingHeadings();
    return titles.length === 1 && !!tidy(approvedTitle) && label(titles[0]) === tidy(approvedTitle);
  }
  // Listen from document creation, including before the first inspection.
  for (const event of ['pointerdown', 'keydown', 'pagehide', 'popstate', 'hashchange']) {
    window.addEventListener(event, () => { interrupted = true }, true);
  }
  window.addEventListener('submit', event => {
    if (!attempted || submitted || !event.isTrusted || event.target !== form || event.submitter !== submitter) {
      possibleSubmit = true;
    } else {
      submitted = true;
    }
  }, true);
  window.addEventListener('click', event => {
    if (attempted) return;
    interrupted = true;
    const button = event.target.closest?.('button,input[type=submit],[role=button]');
    if (button && (button.type === 'submit' || submitText.test(label(button)))) possibleSubmit = true;
  }, true);
  // A pre-existing message blocks filling even before we know the employer's name.
  const receipts = () => all('h1,h2,h3,[role=heading],[role=status]')
    .filter(e => visible(e) && (success.test(label(e)) || named.test(label(e))));
  function confirmed(text) {
    // Do not overlook a caveat or another step outside the receipt heading.
    const page = tidy(document.body.innerText);
    if (page !== text && page !== heading[0] + ' ' + text) return false;
    if (success.test(text)) return true;
    const tail = named.exec(text)?.[1];
    const company = tidy(expected.company);
    return company.length > 0 && company.length <= 80 && /[\p{L}\p{N}]/u.test(company)
      && (tail === company || tail === company + '.' || tail === company + '!');
  }
  const buttons = () => all('button,input[type=submit],[role=button]').filter(e => visible(e) && submitText.test(label(e)));
  const moved = () => location.href !== target || document.URL !== target;
  const blocked = () => interrupted || possibleSubmit || moved()
    || document.visibilityState !== 'visible' || !!document.querySelector(challenge);
  const disabled = el => el.matches(':disabled') || !!el.closest('[aria-disabled=true],[inert]');
  let container, form, upload, file, inputs, expected, heading;

  function scope() {
    if (!samePosting() || blocked() || receipts().length || document.querySelector('base[target]')) return false;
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
  function survey() {
    if (!scope() || upload.files.length) return false;
    inputs = {};
    for (const [key, selector] of Object.entries(fields)) {
      const found = all(selector, container);
      if (!found.length) continue;
      const el = found[0];
      if (found.length !== 1 || Object.values(inputs).includes(el) || el.form !== form ||
          !personal(el) || !visible(el) || disabled(el) || el.readOnly || !['text','email','tel'].includes(el.type)) return false;
      inputs[key] = el;
    }
    const {first,last,full,email} = inputs;
    if (!email || !(full ? !first && !last : first && last)) return false;
    heading = all('h1').filter(visible).map(label);
    return true;
  }
  const intact = () => scope() && all('h1').filter(visible).map(label).join('\n') === heading.join('\n')
    && Object.entries(inputs).every(([key,el]) => {
    const current = all(fields[key], container);
    return current.length === 1 && current[0] === el && el.form === form && personal(el) && visible(el)
      && !disabled(el) && !el.readOnly && ['text','email','tel'].includes(el.type);
  });
  const matches = () => intact() && Object.entries(inputs).every(([key,el]) => el.value === expected[key])
    && upload.files.length === 1 && upload.files[0] === file;

  // Everything below up to `inspect` serves forms that are only filled in.
  let area, owner, given = false, disclosed = false;
  const writable = el => el.form === owner && personal(el) && visible(el) && !disabled(el) && !el.readOnly
    && ['text','email','tel'].includes(el.type) && !el.closest(captcha);
  const attachable = el => !disabled(el) && !el.closest(captcha);
  function foreign(root) {
    return [root, ...all('[formaction]', root)].some(el => {
      const address = el.getAttribute(el === root ? 'action' : 'formaction');
      if (!address) return false;
      try {
        const url = new URL(address, document.baseURI);
        return url.protocol !== location.protocol || url.host !== location.host;
      } catch { return true }
    });
  }
  // The CV control identifies the application form. Never fall back to another form
  // (e.g. a newsletter), even if the application disappears during an input event.
  function locate() {
    const files = all(resume);
    if (!files.length || !files.every(attachable)) return false;
    owner = files[0].form;
    area = owner || (location.hostname === 'jobs.ashbyhq.com' && files[0].closest('[role=tabpanel]'));
    return !!area && visible(area) && !foreign(area)
      && files.every(el => el.form === owner && area.contains(el))
      && all(fields.email, area).some(writable);
  }
  const lost = () => !samePosting() || possibleSubmit || moved() || !area?.isConnected || !visible(area)
    || foreign(area) || all(login).some(visible) || !!document.querySelector('base[target]');

  function inspect() {
    if (receipts().length || moved() || all(login).some(visible)) return 'manual';
    if (blocked()) tainted = true;
    if (document.readyState !== 'complete') return 'wait';
    if (document.querySelector(resume)) {
      if (!samePosting()) return 'title';
      if (!locate()) return 'manual';
      strict = !tainted && survey();
      // As before, a form that once looked different never becomes a simple one.
      if (strict) return 'ready';
      tainted = true;
      return 'ready';
    }
    return 'wait';
  }
  function change(el, still) {
    el.dispatchEvent(new Event('input', {bubbles:true}));
    if (still()) el.dispatchEvent(new Event('change', {bubbles:true}));
  }
  function attach(control) {
    const transfer = new DataTransfer();
    transfer.items.add(file);
    disclosed = true;
    control.files = transfer.files;
    given = true;
  }
  function fillStrict(arg) {
    if (!arg.title || heading.length !== 1 || heading[0] !== tidy(arg.title)) return false;
    if (!intact() || upload.files.length || !arg.first || !arg.last || !arg.email) return false;
    for (const [key,el] of Object.entries(inputs)) {
      if (el.value && el.value !== expected[key]) return false;
    }
    for (const [key,el] of Object.entries(inputs)) {
      if (!intact() || upload.files.length) return false;
      if (!el.value && expected[key]) {
        disclosed = true;
        el.value = expected[key];
        change(el, intact);
      }
      if (el.value !== expected[key]) return false;
    }
    if (!intact() || upload.files.length) return false;
    attach(upload);
    change(upload, intact);
    return matches();
  }
  // Fills what is empty and unambiguous, leaves everything else alone.
  function fillKnown() {
    if (lost()) return false;
    let touched = given;
    for (const [key, selector] of Object.entries(fields)) {
      if (lost()) return touched;
      const found = all(selector, area).filter(writable);
      if (!expected[key] || found.length !== 1) continue;
      if (!found[0].value) {
        disclosed = true;
        found[0].value = expected[key];
        change(found[0], () => !lost());
      }
      touched ||= found[0].value === expected[key];
    }
    const files = lost() ? [] : all(resume, area).filter(el => el.form === owner && attachable(el));
    if (!given && files.length === 1 && !files[0].files.length) {
      attach(files[0]);
      change(files[0], () => !lost());
    }
    return touched || given;
  }
  function fill(arg) {
    if (filling || !samePosting() || approvedTitle !== null && tidy(arg.title) !== tidy(approvedTitle)) return 'manual';
    filling = true;
    const bytes = new Uint8Array(arg.data.length);
    for (let i=0; i<bytes.length; ++i) bytes[i] = arg.data.charCodeAt(i);
    file = new File([bytes],arg.name,{type:arg.mime});
    expected = {first:arg.first, last:arg.last, full:arg.first+' '+arg.last, email:arg.email, phone:arg.phone, title:arg.title, company:arg.company};
    if (strict) strict = fillStrict(arg);
    const filled = strict || (!disclosed && fillKnown());
    if (disclosed && !samePosting()) return 'titleChanged';
    if (disclosed && lost()) return 'unclear';
    return filled || disclosed ? 'filled' : 'manual';
  }

  function question(el) {
    const group = ['radio','checkbox'].includes(el.type) && el.closest('fieldset,[role=group],[role=radiogroup]');
    const by = (group || el).getAttribute('aria-labelledby');
    const linked = by && by.split(/\s+/).map(id => document.getElementById(id)?.innerText || '').join(' ');
    // Lever puts the prompt in a sibling of the input wrapper. The control
    // name may just be a field ID and its placeholder is usually generic.
    const prompt = el.closest('.application-question')?.querySelector('.application-label .text');
    return tidy(group && group.querySelector('legend')?.innerText || linked || el.labels?.[0]?.innerText
      || el.getAttribute('aria-label') || prompt?.innerText || el.placeholder || el.getAttribute('name'));
  }
  function answered(el) {
    if (['radio','checkbox'].includes(el.type)) return el.checked
      || !!el.name && all(`input[type=${el.type}]`, area).some(other => other.name === el.name && other.checked);
    if (el.type === 'file') return el.files.length > 0;
    return !!tidy(el.value ?? el.textContent);
  }
  function report() {
    if (strict && !matches()) strict = false;
    if (disclosed && !samePosting()) return 'titleChanged';
    if (disclosed && lost()) return 'unclear';
    const filled = [], open = new Set(), known = new Set();
    if (!area?.isConnected) return JSON.stringify({complete:false, filled, open:['Formular hat sich geändert, alle Angaben prüfen']});
    for (const [key, selector] of Object.entries(fields)) {
      const found = all(selector, area).filter(writable);
      if (!found.length || !expected[key]) continue;
      for (const el of found) known.add(el);
      if (found.length === 1 && found[0].value === expected[key]) filled.push(names[key]);
      else open.add(names[key] + ' prüfen');
    }
    const files = all(resume, area);
    for (const el of files) known.add(el);
    if (given && files.length === 1 && files[0].form === owner
        && files[0].files.length === 1 && files[0].files[0] === file) filled.push('Lebenslauf');
    else open.add('Lebenslauf selbst auswählen');
    if (consent()) open.add('Hinweise zur Einwilligung prüfen');
    if (!strict) {
      const title = postingHeadings().map(label);
      if (!title.includes(tidy(expected.title))) {
        open.add('Stellentitel prüfen' + (title.length ? ': „' + title[0].slice(0,100) + '“' : ''));
      }
      if (document.querySelector(captcha)) open.add('Sicherheitsabfrage (CAPTCHA), falls sie erscheint');
    }
    const controls = `input:not([type=hidden]),select,textarea,[role=combobox],[role=textbox],[role=listbox],
      [role=radiogroup],[role=checkbox],[role=switch],[role=radio],[contenteditable]:not([contenteditable=false i])`;
    for (const el of all(controls, area)) {
      if (known.has(el) || disabled(el) || el.closest(captcha)
          || ['submit','button','reset','image'].includes(el.type)) continue;
      const text = question(el);
      const needed = el.required || el.getAttribute('aria-required') === 'true' || /[*✱]$/.test(text);
      if (needed && !answered(el)) open.add(text.replace(/[\s*✱]+$/, '').slice(0,160) || 'Pflichtfeld ohne Beschriftung');
    }
    if (open.size) strict = false;
    return JSON.stringify({complete:strict, filled, open:[...open].slice(0,30)});
  }
  function submit() {
    if (disclosed && !samePosting()) return 'titleChanged';
    if (!strict || attempted || !matches() || heading.length !== 1 || !heading[0]) return 'manual';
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
    if (consent() || container.querySelector(`[aria-invalid=true],[aria-busy=true],[role=alert]:not(:empty),[role=combobox],
        [role=checkbox],[role=radio],[role=radiogroup],[role=textbox],[role=searchbox],[role=listbox],[role=switch],[role=slider],
        [role=spinbutton],[contenteditable]:not([contenteditable=false i])`)) return 'manual';
    // A plain-text condition is not a form control. Only simple, known label text
    // and the approved button may accompany the fields for a one-click submission.
    const prose = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
    while (prose.nextNode()) {
      const node = prose.currentNode;
      if (button.contains(node) || node.parentElement.closest('script,style,template')) continue;
      const text = tidy(node.textContent);
      if (text && !/^(?:name|full name|first name|last name|vorname|nachname|e-?mail(?:[- ]?(?:adresse|address))?|phone(?: number)?|telefon(?:nummer)?|resume|cv|lebenslauf)?[\s:✱*]*$/i.test(text)) return 'manual';
    }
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
    submitter = button;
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
      case 'report': return report();
      case 'submit': return submit();
      case 'receipt':
        if (!attempted || !submitted || blocked()) return 'unclear';
        const found = receipts();
        if (!found.length) return 'wait';
        if (found.length === 1 && !buttons().length && !document.querySelector(resume)
            && !container.isConnected && !document.querySelector('[aria-invalid=true],[aria-busy=true],[role=alert]:not(:empty)')
            && confirmed(label(found[0]))) return 'confirmed';
        return 'unclear';
      default: return 'manual';
    }
  };
}
"#;
