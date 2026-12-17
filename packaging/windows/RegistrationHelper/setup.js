const ru = navigator.language.startsWith("ru");
const t = (a, b) => ru ? a : b;
document.documentElement.lang = ru ? "ru" : "en";
const intro = document.querySelector("#intro");
const statusLine = document.querySelector("#status");
const button = document.querySelector("button");
const back = t("Открой Spotify Dashboard и нажми Create app. После установки помощника обнови вкладку.", "Open the Spotify Dashboard and choose Create app. Reload the tab after installing the helper.");
const manual = t("Проверь поля вручную. Адрес возврата есть в Spotirust.", "Check the fields manually. The redirect address is shown in Spotirust.");
const copy = t("Скопировать Client ID", "Copy Client ID");
const fill = t("Заполнить форму", "Fill in the form");
async function init() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  const send = message => chrome.tabs.sendMessage(tab.id, message, { frameId: 0 });
  const page = await send("page");
  if (page !== "overview" && page !== "create") throw new Error();
  const overview = page === "overview";
  intro.textContent = overview
    ? t("Скопируй ID приложения из адреса страницы, затем вернись в Spotirust.", "Copy the app ID from the page address, then return to Spotirust.")
    : t("Заполним пустые поля, попробуем добавить адрес и выбрать Web API. Проверь данные и условия.", "We’ll fill blank fields and try to add the address and select Web API. Review the details and terms.");
  button.textContent = overview ? copy : fill;
  button.disabled = false;
  button.onclick = async () => {
    button.disabled = true;
    try {
      const result = await send(overview ? "id" : "fill");
      if (overview) {
        if (!/^[a-f0-9]{32}$/i.test(result)) throw new Error();
        await navigator.clipboard.writeText(result);
        statusLine.textContent = t("Готово. В Spotirust нажми «Вставить и войти».", "In Spotirust, choose Paste Client ID and sign in.");
      } else {
        statusLine.textContent = result === "filled"
          ? t("Проверь адрес и Web API. Нажми Add, если адрес не добавлен. После Save снова открой помощник.", "Check the address and Web API. Press Add if the address is missing. After Save, reopen the helper.")
          : manual;
      }
    } catch {
      statusLine.textContent = overview ? t("Скопируй Client ID на странице вручную.", "Copy the Client ID on the page manually.") : manual;
    } finally { button.disabled = false; }
  };
}
init().catch(() => { intro.textContent = back; button.hidden = true; });
