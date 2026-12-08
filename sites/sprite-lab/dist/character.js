const characterForm = document.querySelector("#character-form");
const characterSubmit = characterForm.querySelector("button");
const characterStatus = document.querySelector("#character-status");
const roleNames = { assassin: "암살자", guardian: "수호기사", summoner: "소환사", swordsman: "검사", mage: "마법사", monk: "몽크", saint: "성자", archer: "궁수" };

function showCharacterStatus(message = "") {
  characterStatus.textContent = message;
  characterStatus.hidden = !message;
}

function showCreatedCharacter(character) {
  const heading = document.querySelector("#character-heading");
  heading.textContent = "캐릭터 생성 완료";
  document.querySelector("#character-identity").textContent = character.name + " · " + roleNames[character.role];
  characterForm.hidden = true;
  document.querySelector("#character-result").hidden = false;
  heading.focus();
}

characterForm.addEventListener("submit", async event => {
  event.preventDefault();
  const payload = Object.fromEntries(new FormData(characterForm));
  characterSubmit.disabled = true;
  showCharacterStatus();
  try {
    const response = await spriteAccount.fetchWithSession("/api/character", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (response.status === 401) return;
    if (response.status === 400) {
      showCharacterStatus("캐릭터 이름을 1~16자로 입력해 주세요.");
      characterForm.elements.name.focus();
    } else if (!response.ok) {
      throw new Error();
    } else {
      showCreatedCharacter(await response.json());
      return;
    }
  } catch {
    showCharacterStatus("캐릭터를 만들지 못했습니다. 다시 시도해 주세요.");
  }
  characterSubmit.disabled = false;
});

spriteAccount.requireSession().then(account => {
  if (!account) return;
  spriteAccount.showGameAccount(account);
  if (!characterForm.elements.name.value) characterForm.elements.name.value = account.displayName;
  characterSubmit.disabled = false;
}).catch(() => showCharacterStatus("계정 정보를 불러오지 못했습니다. 페이지를 새로고침해 주세요."));
