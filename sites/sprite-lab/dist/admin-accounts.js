const accountRoles = { assassin: "암살자", guardian: "수호기사", summoner: "소환사", swordsman: "검사", mage: "마법사", monk: "몽크", saint: "성자", archer: "궁수" };
const accountDateFormat = new Intl.DateTimeFormat("ko-KR", {
  dateStyle: "medium", timeStyle: "short", timeZone: "Asia/Seoul",
});
const accountCountFormat = new Intl.NumberFormat("ko-KR");

class AccountDirectory {
  constructor() {
    this.search = document.querySelector("#account-search");
    this.submit = this.search.querySelector("[type=submit]");
    this.status = document.querySelector("#account-list-status");
    this.rows = document.querySelector("#account-rows");
    this.table = this.rows.closest(".admin-table-scroll");
    this.pages = document.querySelector("#account-pages");
    this.previous = document.querySelector("#account-previous");
    this.next = document.querySelector("#account-next");
    this.term = "";
    this.cursors = [""];
    this.nextCursor = null;
  }

  async start() {
    const account = await spriteAccount.requireSession();
    if (!account) return;
    spriteAccount.showGameAccount(account);
    this.search.addEventListener("submit", event => {
      event.preventDefault();
      this.load(this.search.elements.q.value.trim(), [""]);
    });
    this.previous.addEventListener("click", () => this.load(this.term, this.cursors.slice(0, -1)));
    this.next.addEventListener("click", () => this.load(this.term, [...this.cursors, this.nextCursor]));
    await this.load("", [""]);
  }

  async load(term, cursors) {
    if (this.loading) return;
    this.loading = true;
    this.previous.disabled = this.next.disabled = this.submit.disabled = true;
    this.status.textContent = "계정을 불러오는 중…";
    try {
      const params = new URLSearchParams({ q: term });
      if (cursors.at(-1)) params.set("after", cursors.at(-1));
      const response = await spriteAccount.fetchWithSession("/api/admin/accounts?" + params, { cache: "no-store" });
      if (response.status === 403) throw new Error("유저 목록에 접근할 수 없습니다.");
      if (response.status === 400) throw new Error("검색어를 32자 이내로 입력해 주세요.");
      if (!response.ok) throw new Error("유저 목록을 불러오지 못했습니다. 다시 시도해 주세요.");
      const { accounts, total, next } = await response.json();
      this.rows.replaceChildren(...accounts.map(account => this.row(account)));
      this.table.hidden = !accounts.length;
      this.status.textContent = total
        ? (term ? "검색 결과 " : "전체 ") + accountCountFormat.format(total) + "명 · " + cursors.length + "페이지"
        : (term ? "검색 결과가 없습니다." : "가입한 계정이 없습니다.");
      this.term = term;
      this.cursors = cursors;
      this.nextCursor = next;
      this.pages.hidden = cursors.length === 1 && !next;
    } catch (error) {
      this.status.textContent = error.message;
    } finally {
      this.loading = false;
      this.submit.disabled = false;
      this.previous.disabled = this.cursors.length === 1;
      this.next.disabled = !this.nextCursor;
    }
  }

  row(account) {
    const row = document.createElement("tr");
    const username = document.createElement("th");
    username.scope = "row";
    username.textContent = account.username;
    row.append(username);
    row.insertCell().textContent = account.displayName;
    const character = row.insertCell();
    if (account.character) {
      const link = document.createElement("a");
      link.href = "/admin?" + new URLSearchParams({ q: account.username, character: account.id });
      link.textContent = account.character.name;
      const role = document.createElement("span");
      role.className = "admin-account-character-role";
      role.textContent = accountRoles[account.character.role];
      character.append(link, role);
    } else {
      character.textContent = "미생성";
    }
    row.insertCell().textContent = account.emailVerified ? "완료" : "미인증";
    const date = new Date(account.createdAt * 1000);
    const time = document.createElement("time");
    time.dateTime = date.toISOString();
    time.textContent = accountDateFormat.format(date);
    row.insertCell().append(time);
    return row;
  }
}

const accountDirectory = new AccountDirectory();
accountDirectory.start().catch(() => {
  accountDirectory.status.textContent = "유저 목록을 불러오지 못했습니다. 새로고침해 주세요.";
});
