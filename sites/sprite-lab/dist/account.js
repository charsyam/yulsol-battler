const spriteAccount = {
  channel: typeof BroadcastChannel === "function" ? new BroadcastChannel("sprite-lab:account") : null,

  loginURL() {
    const login = new URL("/login", location.origin);
    login.searchParams.set("next", location.pathname + location.search + location.hash);
    return login.href;
  },

  redirectToLogin() {
    if (this.redirecting) return;
    this.redirecting = true;
    clearTimeout(this.refreshTimer);
    location.replace(this.loginURL());
  },

  async session() {
    const response = await fetch("/api/auth/me", { cache: "no-store" });
    if (response.status === 401) return this.refresh(this.connection);
    if (!response.ok) throw new Error("계정 정보를 확인할 수 없습니다.");
    return response.json();
  },

  async refresh(connection) {
    const headers = connection ? { "X-Sprite-Connection": connection } : {};
    const response = await fetch("/api/auth/refresh", { method: "POST", headers });
    if ([401, 404, 405].includes(response.status)) return null;
    if (!response.ok) throw new Error("로그인을 갱신할 수 없습니다.");
    return response.json();
  },

  async requireSession() {
    if (this.redirecting) return null;
    const account = await this.session();
    if (!account) this.redirectToLogin();
    return account;
  },

  async fetchWithSession(url, options) {
    const response = await fetch(url, options);
    if (response.status !== 401 || !await this.requireSession()) return response;
    const retry = await fetch(url, options);
    if (retry.status === 401) this.redirectToLogin();
    return retry;
  },

  trackExpiry(access, connection) {
    clearTimeout(this.refreshTimer);
    this.connection = connection;
    if (!Number.isFinite(access?.accessExpiresIn) || this.redirecting) return;
    const seconds = access.renewable ? Math.max(1, access.accessExpiresIn - 60) : access.accessExpiresIn + 1;
    this.refreshTimer = setTimeout(() => this.renew(connection), seconds * 1000);
  },

  async renew(connection) {
    const current = () => !this.redirecting && !this.loggingOut && this.connection === connection;
    if (!current()) return;
    try {
      const access = await this.refresh(connection);
      if (!current()) return;
      if (access) this.trackExpiry(access, connection);
      else this.redirectToLogin();
    } catch {
      if (current()) this.refreshTimer = setTimeout(() => this.renew(connection), 15000);
    }
  },

  showGameAccount(account) {
    const bar = document.querySelector("#game-account");
    const button = bar.querySelector("button");
    const status = document.querySelector("#game-account-status");
    bar.querySelector("output").textContent = account.displayName;
    bar.hidden = false;
    this.trackExpiry(account);
    const recheck = () => this.requireSession().then(access => {
      if (!this.connection && access) this.trackExpiry(access);
    }).catch(() => {});
    this.channel?.addEventListener("message", recheck);
    window.addEventListener("pageshow", event => { if (event.persisted) recheck(); });
    button.addEventListener("click", async () => {
      button.disabled = true;
      this.loggingOut = true;
      status.hidden = true;
      try {
        const response = await fetch("/api/auth/logout", { method: "POST" });
        if (!response.ok) throw new Error();
        this.channel?.postMessage("logout");
        this.redirectToLogin();
      } catch {
        this.loggingOut = false;
        clearTimeout(this.refreshTimer);
        this.refreshTimer = setTimeout(() => this.renew(this.connection), 15000);
        button.disabled = false;
        status.textContent = "로그아웃하지 못했습니다. 다시 시도해 주세요.";
        status.hidden = false;
      }
    });
  },
};

function accountDestination() {
  const next = new URLSearchParams(location.search).get("next");
  if (!next) return "/lobby";
  try {
    const target = new URL(next, location.origin);
    if (target.origin === location.origin && ["/", "/online", "/lobby", "/character", "/play.html", "/admin", "/admin/accounts"].includes(target.pathname)) {
      return target.pathname + target.search + target.hash;
    }
  } catch {
    return "/lobby";
  }
  return "/lobby";
}

function setupAccountForm(form) {
  const modes = [...document.querySelectorAll("[data-account-mode]")];
  const status = document.querySelector("#account-status");
  const display = form.elements.displayName;
  const email = form.elements.email;
  const registration = document.querySelector("#account-registration-fields, #account-name-field");
  const password = form.elements.password;
  const submit = form.querySelector("button[type=submit]");
  const verification = document.querySelector("#account-verification");
  const proof = document.querySelector("#account-verify-form");
  const destination = accountDestination();
  const messages = {
    invalid_username: "아이디는 영문, 숫자, 밑줄, 하이픈으로 3~24자를 입력해 주세요.",
    invalid_display_name: "게임에 표시할 이름을 1~16자로 입력해 주세요.",
    invalid_email: "유효한 이메일 주소를 입력해 주세요.",
    invalid_password: "비밀번호를 8~128자로 입력해 주세요.",
    invalid_credentials: "아이디 또는 비밀번호를 확인해 주세요.",
    account_taken: "이미 사용 중인 아이디 또는 이메일입니다.",
    username_taken: "이미 사용 중인 아이디입니다.",
    busy: "시도가 많습니다. 잠시 뒤 다시 시도해 주세요.",
    email_wait: "인증 번호는 1분에 한 번 보낼 수 있습니다. 받은 번호를 입력하거나 잠시 뒤 다시 시도해 주세요.",
    email_delivery_failed: "이메일을 보내지 못했습니다. 잠시 뒤 로그인부터 다시 시도해 주세요.",
    invalid_code: "현재 로그인 요청에 해당하는 메일의 6자리 인증 번호를 확인해 주세요.",
    invalid_challenge: "인증 시간이 지났거나 입력 횟수를 초과했습니다. 처음부터 다시 시도해 주세요.",
  };
  let mode = "login";
  const showStatus = (message, success = false) => {
    status.textContent = message;
    status.hidden = !message;
    status.toggleAttribute("data-success", success);
  };
  const setMode = next => {
    mode = next;
    const registering = mode === "register";
    for (const button of modes) button.setAttribute("aria-pressed", String(button.dataset.accountMode === mode));
    registration.hidden = display.disabled = !registering;
    display.required = registering;
    if (email) {
      email.disabled = !registering;
      email.required = registering;
    }
    password.autocomplete = registering ? "new-password" : "current-password";
    submit.textContent = registering ? "회원가입" : "로그인";
    form.action = "/api/auth/" + mode;
    showStatus("");
  };
  const setControls = (buttons, disabled) => { for (const button of buttons) button.disabled = disabled; };
  const loginButtons = [...modes, submit];
  const modesContainer = modes[0].parentElement;
  const request = async (endpoint, payload) => {
    const response = await fetch(endpoint, {
      method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(payload),
    });
    const result = await response.json().catch(() => null);
    if (!response.ok) throw new Error(messages[result?.error] ?? "계정 요청을 처리하지 못했습니다. 다시 시도해 주세요.");
    return result;
  };
  const showChallenge = challenge => {
    const needsEmail = challenge.needsEmail;
    password.value = "";
    modesContainer.hidden = form.hidden = true;
    verification.hidden = false;
    const reference = challenge.requestReference ? ` 메일 제목의 요청 ID ${challenge.requestReference}를 확인해 주세요.` : "";
    document.querySelector("#account-verification-info").textContent = needsEmail
      ? "인증 번호를 받을 이메일 주소를 입력해 주세요."
      : `${challenge.emailHint ?? "등록한 이메일"}로 보낸 6자리 인증 번호를 입력해 주세요.${reference}`;
    proof.elements.email.hidden = proof.elements.email.disabled = !needsEmail;
    proof.elements.code.hidden = proof.elements.code.disabled = needsEmail;
    proof.elements.email.value = proof.elements.code.value = "";
    proof.querySelector("label[for=account-enroll-email]").hidden = !needsEmail;
    proof.querySelector("label[for=account-email-code]").hidden = needsEmail;
    proof.querySelector("button[type=submit]").textContent = needsEmail ? "인증 번호 보내기" : "인증하고 로그인";
    proof.action = needsEmail ? "/api/auth/enroll-email" : "/api/auth/verify-email";
    showStatus("");
    (needsEmail ? proof.elements.email : proof.elements.code).focus();
  };
  if (proof) {
    proof.elements.code.addEventListener("paste", event => {
      const pasted = event.clipboardData?.getData("text/plain") ?? "";
      const code = pasted.normalize("NFKC").replace(/[\s-]/g, "");
      if (!/^[0-9]{6}$/.test(code)) return;
      event.preventDefault();
      proof.elements.code.value = code;
    });
    const back = verification.querySelector("button[type=button]");
    const proofButtons = [proof.querySelector("button[type=submit]"), back];
    back.addEventListener("click", () => {
      verification.hidden = true;
      modesContainer.hidden = form.hidden = false;
      setMode("login");
      password.focus();
    });
    proof.addEventListener("submit", async event => {
      event.preventDefault();
      const payload = proof.elements.email.disabled
        ? { code: proof.elements.code.value }
        : { email: proof.elements.email.value };
      setControls(proofButtons, true);
      showStatus("");
      try {
        const result = await request(proof.action, payload);
        if (result?.verificationRequired) showChallenge(result);
        else {
          proof.elements.code.value = "";
          location.replace(destination);
          return;
        }
      } catch (error) {
        showStatus(error.message);
      }
      setControls(proofButtons, false);
    });
  }
  for (const button of modes) button.addEventListener("click", () => setMode(button.dataset.accountMode));
  form.addEventListener("submit", async event => {
    event.preventDefault();
    const payload = { username: form.elements.username.value, password: password.value };
    const registering = mode === "register";
    if (registering) {
      payload.displayName = display.value;
      if (email) payload.email = email.value;
    }
    setControls(loginButtons, true);
    showStatus("");
    try {
      const result = await request(form.action, payload);
      if (result?.verificationRequired) showChallenge(result);
      else if (registering) {
        form.elements.username.value = result?.username ?? payload.username;
        password.value = "";
        setMode("login");
        showStatus("가입이 완료됐습니다. 로그인할 때 이메일 인증 번호를 보내드립니다.", true);
        password.focus();
      } else {
        password.value = "";
        location.replace(destination);
        return;
      }
    } catch (error) {
      showStatus(error.message);
    }
    setControls(loginButtons, false);
  });
  setMode(new URLSearchParams(location.search).get("mode") === "register" ? "register" : "login");
  spriteAccount.session().then(account => {
    if (account) location.replace(destination);
    else setControls(loginButtons, false);
  }).catch(() => {
    showStatus("계정 정보를 확인할 수 없습니다. 다시 시도해 주세요.");
    setControls(loginButtons, false);
  });
}

const accountForm = document.querySelector("#account-form");
if (accountForm) setupAccountForm(accountForm);
