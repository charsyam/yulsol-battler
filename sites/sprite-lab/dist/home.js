const homeClasses = {
  assassin: {name:"암살자",style:"빠른 근접전 · 기습 돌진",title:"그림자 사이를 가르는 칼날.",description:"쌍단검으로 짧고 빠르게 공격하고, 그림자 돌진으로 적의 틈을 파고드세요. 가까이 모인 적에게 그림자 난무를 펼칩니다.",skills:["그림자 돌진","그림자 난무"]},
  guardian: {name:"수호기사",style:"방패 전위 · 아군 보호",title:"동료 앞을 지키는 방패.",description:"단단한 갑옷과 방패로 전선을 지키세요. 방패 돌진으로 적을 밀어내고 수호의 결계로 주변 아군이 받는 피해를 줄입니다.",skills:["방패 돌진","수호의 결계"]},
  summoner: {name:"소환사",style:"원거리 마법 · 정령 동행",title:"혼자가 아닌 모험.",description:"마력탄으로 적을 견제하고, 따라다니며 가까운 적을 공격하는 정령을 소환하세요. 정령 군단은 세 정령을 불러 전투를 돕습니다.",skills:["정령 소환","정령 군단"]},
  archer: {name:"궁수",style:"원거리 물리 · 관통 사격",title:"바람을 가르는 화살.",description:"빠른 화살로 거리를 유지하고 관통 사격으로 적의 대열을 꿰뚫으세요. 화살비를 쏟아 적의 진입을 막습니다.",skills:["관통 사격","화살비"]},
  swordsman: { name: "검사", style: "근접 돌파 · 연속 공격", title: "검 끝으로 여는 길.", description: "적진으로 뛰어들어 연속 공격을 이어가세요. 검을 치켜들며 솟아오르는 승룡참과 휠윈드로 전장의 흐름을 바꿉니다.", skills: ["승룡참", "휠윈드"] },
  mage: { name: "마법사", style: "원거리 마법 · 전장 제어", title: "별빛을 모아, 한 번에.", description: "거리를 두고 마법 투사체를 날려 적을 견제하세요. 중력 우물로 적을 한곳에 끌어모아 동료의 공격 기회를 만듭니다.", skills: ["마법 투사체", "중력 우물"] },
  monk: { name: "몽크", style: "근접 격투 · 범위 타격", title: "주먹에 담은 천둥.", description: "물러서지 않는 근접 격투로 적의 틈을 파고드세요. 천둥 강타로 주변의 적들을 한꺼번에 타격하고 전장을 뒤흔듭니다.", skills: ["공중 연속 공격", "천둥 강타"] },
  saint: { name: "성자", style: "마법 공격 · 파티 회복", title: "함께 싸우는 빛.", description: "전투와 회복을 함께 책임지는 동료가 되어주세요. 성역을 펼쳐 같은 방의 아군을 회복시키고, 원정을 끝까지 이어갑니다.", skills: ["마법 공격", "성역"] },
};
const homeAdventures = {
  eclipse: { name: "황혼의 성소", stages: 5, story: "마지막 등불이 꺼진 밤, 오래된 성소의 종이 울렸습니다. 침묵한 예배당과 깨진 거울 회랑을 지나, 봉인을 지키던 수호자가 왜 검을 들었는지 밝혀내세요.", route: "꺼진 등불길 · 갈라진 예배당 · 거울 회랑 · 봉인의 제단 · 황혼의 성소" },
  ruins: { name: "잠든 유적", stages: 7, story: "숲 아래에서 오래된 마력이 다시 흐르기 시작했습니다. 가시숲과 포자 습지를 넘어 일곱 구역을 돌파하세요. 마지막 봉인 뒤에서 유적 수호자가 기다립니다.", route: "가시숲 · 포자 습지 · 빈굴 협곡 · 수정 회랑 · 철벽 광장 · 봉인 계단 · 수호자의 방" },
  marsh: { name: "안개의 수렁", stages: 5, story: "나루의 불빛이 하나둘 물속으로 사라집니다. 물안개를 헤치고 뒤엉킨 뿌리길을 지나, 가라앉은 제단으로 향하세요. 수렁의 심장에서 거신이 깨어납니다.", route: "갈대 나루 · 물안개 둔덕 · 뒤엉킨 뿌리길 · 가라앉은 제단 · 수렁의 심장" },
  glacier: { name: "서리의 성채", stages: 5, story: "바람마저 얼어붙은 성채에 푸른 균열이 번집니다. 얼음 낭떠러지와 서리 성문을 넘어 빙결 왕좌로 향하세요. 겨울을 지키는 빙하 파수왕과의 전투가 시작됩니다.", route: "설원 초소 · 얼음 낭떠러지 · 푸른 균열 · 서리 성문 · 빙결 왕좌" },
};
let homeAccount = null;
let selectedAdventure = "eclipse";
function updateHomeEntry() {
  for (const element of document.querySelectorAll("[data-guest]")) element.hidden = Boolean(homeAccount);
  for (const element of document.querySelectorAll("[data-member]")) element.hidden = !homeAccount;
  for (const link of document.querySelectorAll("[data-entry]")) {
    link.textContent = homeAccount ? "로비 입장하기" : "모험 시작하기";
    link.href = homeAccount ? "/lobby" : "/login?mode=register&next=%2F";
  }
  const next = "/lobby?scenario=" + selectedAdventure;
  document.querySelector("#adventure-entry").href = homeAccount ? next : "/login?next=" + encodeURIComponent(next);
}
async function checkHomeAccount() {
  try {
    homeAccount = await spriteAccount.session();
    document.querySelector("#home-session").textContent = homeAccount
      ? homeAccount.displayName + "님, 다시 오신 걸 환영합니다."
      : "설치 없이, 브라우저에서 바로 플레이";
    updateHomeEntry();
  } catch {
    document.querySelector("#home-session").textContent = "로그인 상태를 확인하지 못했습니다. 로그인 페이지에서 다시 확인해 주세요.";
  }
}
function setupHomeTabs(selector, update) {
  const tabs = [...document.querySelectorAll(selector)];
  function select(tab) {
    for (const item of tabs) {
      item.setAttribute("aria-selected", String(item === tab));
      item.tabIndex = item === tab ? 0 : -1;
    }
    update(tab);
  }
  for (const [index, tab] of tabs.entries()) {
    tab.addEventListener("click", () => select(tab));
    tab.addEventListener("keydown", event => {
      let next;
      if (["ArrowRight", "ArrowDown"].includes(event.key)) next = tabs[(index + 1) % tabs.length];
      else if (["ArrowLeft", "ArrowUp"].includes(event.key)) next = tabs[(index + tabs.length - 1) % tabs.length];
      else if (event.key === "Home") next = tabs[0];
      else if (event.key === "End") next = tabs.at(-1);
      if (!next) return;
      event.preventDefault();
      select(next);
      next.focus();
    });
  }
}
setupHomeTabs("[data-class]", tab => {
  const role = tab.dataset.class;
  const data = homeClasses[role];
  document.querySelector("#class-panel").setAttribute("aria-labelledby", tab.id);
  const image = document.querySelector("#class-image");
  image.src = "/assets/refined/" + role + "/south/master.png";
  image.alt = data.name + " 캐릭터";
  document.querySelector("#class-style").textContent = data.style;
  document.querySelector("#class-title").textContent = data.title;
  document.querySelector("#class-description").textContent = data.description;
  document.querySelector("#class-skills").replaceChildren(...data.skills.map(skill => {
    const tag = document.createElement("span"); tag.textContent = skill; return tag;
  }));
});
setupHomeTabs("[data-adventure]", tab => {
  selectedAdventure = tab.dataset.adventure;
  const data = homeAdventures[selectedAdventure];
  document.querySelector("#adventure-panel").setAttribute("aria-labelledby", tab.id);
  document.querySelector("#adventure-title").textContent = data.name;
  document.querySelector("#adventure-meta").textContent = data.stages + "개 구역 · 협동 원정";
  document.querySelector("#adventure-story").textContent = data.story;
  document.querySelector("#adventure-route").textContent = data.route;
  const image = document.querySelector("#adventure-image");
  image.src = "/assets/home/" + selectedAdventure + ".webp";
  image.alt = data.name + " 실제 플레이 화면";
  updateHomeEntry();
});
const shotDialog = document.querySelector("#shot-dialog");
let openedShot;
for (const button of document.querySelectorAll("[data-shot]")) button.addEventListener("click", () => {
  openedShot = button;
  const image = document.querySelector("#expanded-shot");
  image.src = button.dataset.shot;
  image.alt = button.dataset.caption;
  document.querySelector("#shot-caption").textContent = button.dataset.caption;
  shotDialog.showModal();
});
document.querySelector("#close-shot").addEventListener("click", () => shotDialog.close());
shotDialog.addEventListener("click", event => { if (event.target === shotDialog) {
  const box = shotDialog.getBoundingClientRect();
  if (event.clientX < box.left || event.clientX > box.right || event.clientY < box.top || event.clientY > box.bottom) shotDialog.close();
} });
shotDialog.addEventListener("close", () => openedShot?.focus());
spriteAccount.channel?.addEventListener("message", checkHomeAccount);
window.addEventListener("pageshow", event => { if (event.persisted) checkHomeAccount(); });
document.addEventListener("visibilitychange", () => { if (!document.hidden) checkHomeAccount(); });
checkHomeAccount();

const gameplayVideo = document.querySelector("#gameplay-video");
if (gameplayVideo) {
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const connection = navigator.connection;
  const allowAutoplay = () => !reducedMotion.matches && !connection?.saveData;
  const playHighlight = () => gameplayVideo.play().catch(() => {
    // The poster and native controls remain available when autoplay is blocked.
  });
  function updateVideoPreference() {
    gameplayVideo.autoplay = allowAutoplay();
    gameplayVideo.preload = allowAutoplay() ? "metadata" : "none";
    if (allowAutoplay() && !document.hidden) playHighlight();
    else gameplayVideo.pause();
  }
  let resumeWhenVisible = false;
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      resumeWhenVisible = !gameplayVideo.paused;
      gameplayVideo.pause();
    } else if (resumeWhenVisible && allowAutoplay()) {
      resumeWhenVisible = false;
      playHighlight();
    }
  });
  reducedMotion.addEventListener("change", updateVideoPreference);
  connection?.addEventListener("change", updateVideoPreference);
  updateVideoPreference();
}
