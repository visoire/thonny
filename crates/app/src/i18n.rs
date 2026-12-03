//! Translations with the English text as the key. A missing entry shows in English.
//!
//! The thirteen languages are those Structorizer offers. The texts were written for this project
//! with AI help and have not been checked by native speakers. Every row has all languages, which
//! the compiler enforces. Messages from Python itself stay as Python writes them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    German,
    English,
    French,
    Dutch,
    Luxembourgish,
    Spanish,
    Portuguese,
    Italian,
    ChineseSimplified,
    ChineseTraditional,
    Czech,
    Russian,
    Polish,
}

impl Language {
    /// In the order the language menu lists them.
    pub const ALL: [Language; 13] = [
        Self::English,
        Self::German,
        Self::French,
        Self::Dutch,
        Self::Luxembourgish,
        Self::Spanish,
        Self::Portuguese,
        Self::Italian,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Czech,
        Self::Russian,
        Self::Polish,
    ];

    /// The BCP 47 tag.
    pub fn tag(self) -> &'static str {
        match self {
            Self::German => "de",
            Self::English => "en",
            Self::French => "fr",
            Self::Dutch => "nl",
            Self::Luxembourgish => "lb",
            Self::Spanish => "es",
            Self::Portuguese => "pt-BR",
            Self::Italian => "it",
            Self::ChineseSimplified => "zh-CN",
            Self::ChineseTraditional => "zh-TW",
            Self::Czech => "cs",
            Self::Russian => "ru",
            Self::Polish => "pl",
        }
    }

    /// The language's name for itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::German => "Deutsch",
            Self::English => "English",
            Self::French => "Français",
            Self::Dutch => "Nederlands",
            Self::Luxembourgish => "Lëtzebuergesch",
            Self::Spanish => "Español",
            Self::Portuguese => "Português (Brasil)",
            Self::Italian => "Italiano",
            Self::ChineseSimplified => "简体中文",
            Self::ChineseTraditional => "繁體中文",
            Self::Czech => "Čeština",
            Self::Russian => "Русский",
            Self::Polish => "Polski",
        }
    }

    /// Column in the table; English is the key itself.
    fn column(self) -> Option<usize> {
        Some(match self {
            Self::English => return None,
            Self::German => 0,
            Self::French => 1,
            Self::Dutch => 2,
            Self::Luxembourgish => 3,
            Self::Spanish => 4,
            Self::Portuguese => 5,
            Self::Italian => 6,
            Self::ChineseSimplified => 7,
            Self::ChineseTraditional => 8,
            Self::Czech => 9,
            Self::Russian => 10,
            Self::Polish => 11,
        })
    }
}

pub fn tr(language: Language, key: &str) -> &str {
    let Some(column) = language.column() else { return key };
    TABLE.iter().find(|(english, _)| *english == key).and_then(|(_, texts)| texts.get(column).copied()).unwrap_or(key)
}

/// Columns: de, fr, nl, lb, es, pt-BR, it, zh-CN, zh-TW, cs, ru, pl.
#[rustfmt::skip]
const TABLE: &[(&str, [&str; 12])] = &[
    // ---- menus and toolbar groups
    ("File", ["Datei", "Fichier", "Bestand", "Fichier", "Archivo", "Arquivo", "File", "文件", "檔案", "Soubor", "Файл", "Plik"]),
    ("Edit", ["Bearbeiten", "Édition", "Bewerken", "Änneren", "Editar", "Editar", "Modifica", "编辑", "編輯", "Úpravy", "Правка", "Edycja"]),
    ("View", ["Ansicht", "Affichage", "Beeld", "Usiicht", "Ver", "Exibir", "Visualizza", "视图", "檢視", "Zobrazit", "Вид", "Widok"]),
    ("Run", ["Ausführen", "Exécuter", "Uitvoeren", "Ausféieren", "Ejecutar", "Executar", "Esegui", "运行", "執行", "Spustit", "Запуск", "Uruchom"]),
    // ---- toolbar captions and menu labels
    ("New", ["Neu", "Nouveau", "Nieuw", "Nei", "Nuevo", "Novo", "Nuovo", "新建", "新增", "Nový", "Новый", "Nowy"]),
    ("Open…", ["Öffnen…", "Ouvrir…", "Openen…", "Opmaachen…", "Abrir…", "Abrir…", "Apri…", "打开…", "開啟…", "Otevřít…", "Открыть…", "Otwórz…"]),
    ("Open", ["Öffnen", "Ouvrir", "Openen", "Opmaachen", "Abrir", "Abrir", "Apri", "打开", "開啟", "Otevřít", "Открыть", "Otwórz"]),
    ("Save", ["Speichern", "Enregistrer", "Opslaan", "Späicheren", "Guardar", "Salvar", "Salva", "保存", "儲存", "Uložit", "Сохранить", "Zapisz"]),
    ("Toggle comment", ["Kommentar an/aus", "Commenter / décommenter", "Commentaar aan/uit", "Kommentar un/aus", "Comentar / descomentar", "Comentar / descomentar", "Commenta / decommenta", "切换注释", "切換註解", "Zakomentovat / odkomentovat", "Закомментировать / раскомментировать", "Przełącz komentarz"]),
    ("Comment", ["Kommentar", "Commenter", "Commentaar", "Kommentar", "Comentar", "Comentar", "Commento", "注释", "註解", "Komentář", "Комментарий", "Komentarz"]),
    ("Run current script", ["Aktuelles Skript ausführen", "Exécuter le script", "Huidig script uitvoeren", "Aktuelle Skript ausféieren", "Ejecutar el programa actual", "Executar o script atual", "Esegui lo script corrente", "运行当前脚本", "執行目前的指令稿", "Spustit aktuální skript", "Запустить текущий скрипт", "Uruchom bieżący skrypt"]),
    ("Debug current script (nicer)", ["Aktuelles Skript debuggen (schöner)", "Déboguer le script (détaillé)", "Huidig script debuggen (netter)", "Aktuelle Skript debuggen (méi schéin)", "Depurar el programa (detallado)", "Depurar o script (detalhado)", "Esegui il debug (dettagliato)", "调试当前脚本（详细）", "偵錯目前的指令稿（詳細）", "Ladit aktuální skript (přehledně)", "Отладка скрипта (подробная)", "Debuguj skrypt (dokładnie)"]),
    ("Debug current script (faster)", ["Aktuelles Skript debuggen (schneller)", "Déboguer le script (rapide)", "Huidig script debuggen (sneller)", "Aktuelle Skript debuggen (méi séier)", "Depurar el programa (rápido)", "Depurar o script (rápido)", "Esegui il debug (veloce)", "调试当前脚本（快速）", "偵錯目前的指令稿（快速）", "Ladit aktuální skript (rychle)", "Отладка скрипта (быстрая)", "Debuguj skrypt (szybko)"]),
    ("Debug", ["Debuggen", "Déboguer", "Debuggen", "Debuggen", "Depurar", "Depurar", "Debug", "调试", "偵錯", "Ladit", "Отладка", "Debuguj"]),
    ("Fast", ["Schnell", "Rapide", "Snel", "Séier", "Rápido", "Rápido", "Veloce", "快速", "快速", "Rychle", "Быстро", "Szybko"]),
    ("Step over", ["Drüber springen", "Pas à pas principal", "Stap eroverheen", "Driwwer sprangen", "Paso por encima", "Passar por cima", "Passa oltre", "单步跳过", "不進入函式", "Krok přes", "Шаг с обходом", "Krok nad"]),
    ("Over", ["Drüber", "Par-dessus", "Erover", "Driwwer", "Encima", "Por cima", "Oltre", "跳过", "跳過", "Přes", "Через", "Nad"]),
    ("Step into", ["Hineinspringen", "Pas à pas détaillé", "Stap erin", "Erasprangen", "Paso hacia dentro", "Entrar na função", "Entra nel passo", "单步进入", "進入函式", "Krok dovnitř", "Шаг с заходом", "Krok do środka"]),
    ("Into", ["Hinein", "Dedans", "Erin", "Eran", "Dentro", "Entrar", "Dentro", "进入", "進入", "Dovnitř", "Внутрь", "Do środka"]),
    ("Step out", ["Herausspringen", "Pas à pas sortant", "Stap eruit", "Erausprangen", "Paso hacia fuera", "Sair da função", "Esci dal passo", "单步跳出", "跳出函式", "Krok ven", "Шаг с выходом", "Krok na zewnątrz"]),
    ("Out", ["Heraus", "Sortir", "Eruit", "Eraus", "Salir", "Sair", "Esci", "跳出", "跳出", "Ven", "Наружу", "Wyjdź"]),
    ("Resume", ["Weiter", "Continuer", "Hervatten", "Weider", "Continuar", "Continuar", "Continua", "继续", "繼續", "Pokračovat", "Продолжить", "Wznów"]),
    ("Run to cursor", ["Bis zum Cursor ausführen", "Exécuter jusqu’au curseur", "Uitvoeren tot de cursor", "Bis bei de Cursor ausféieren", "Ejecutar hasta el cursor", "Executar até o cursor", "Esegui fino al cursore", "运行到光标处", "執行到游標處", "Spustit po kurzor", "Выполнить до курсора", "Uruchom do kursora"]),
    ("To cursor", ["Zum Cursor", "Au curseur", "Tot cursor", "Bis Cursor", "Al cursor", "Ao cursor", "Al cursore", "到光标", "到游標", "Ke kurzoru", "До курсора", "Do kursora"]),
    ("Step back", ["Schritt zurück", "Revenir d’un pas", "Stap terug", "Schrëtt zréck", "Paso atrás", "Voltar um passo", "Passo indietro", "后退一步", "倒退一步", "Krok zpět", "Шаг назад", "Krok wstecz"]),
    ("Back", ["Zurück", "Retour", "Terug", "Zréck", "Atrás", "Voltar", "Indietro", "后退", "返回", "Zpět", "Назад", "Wstecz"]),
    ("Stop/Restart backend", ["Anhalten/Neustarten", "Arrêter / redémarrer Python", "Python stoppen/herstarten", "Python stoppen/nei starten", "Detener / reiniciar Python", "Parar / reiniciar o Python", "Ferma / riavvia Python", "停止/重启解释器", "停止／重新啟動直譯器", "Zastavit / restartovat Python", "Остановить / перезапустить Python", "Zatrzymaj / uruchom ponownie Python"]),
    ("Stop", ["Stopp", "Arrêter", "Stoppen", "Stopp", "Detener", "Parar", "Ferma", "停止", "停止", "Stop", "Стоп", "Stop"]),
    ("Send EOF", ["EOF senden", "Envoyer EOF", "EOF verzenden", "EOF schécken", "Enviar EOF", "Enviar EOF", "Invia EOF", "发送 EOF", "傳送 EOF", "Odeslat EOF", "Отправить EOF", "Wyślij EOF"]),
    ("EOF", ["EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF", "EOF"]),
    ("Clear shell", ["Kommandozeile leeren", "Effacer la console", "Shell wissen", "Konsol eidel maachen", "Limpiar la consola", "Limpar o console", "Pulisci la console", "清空命令行", "清除命令列", "Vymazat konzoli", "Очистить консоль", "Wyczyść konsolę"]),
    ("Clear", ["Leeren", "Effacer", "Wissen", "Eidel maachen", "Limpiar", "Limpar", "Pulisci", "清空", "清除", "Vymazat", "Очистить", "Wyczyść"]),
    ("Variables", ["Variablen", "Variables", "Variabelen", "Variabelen", "Variables", "Variáveis", "Variabili", "变量", "變數", "Proměnné", "Переменные", "Zmienne"]),
    ("Stack", ["Aufrufstapel", "Pile d’appels", "Aanroepstapel", "Opruffstapel", "Pila de llamadas", "Pilha de chamadas", "Pila delle chiamate", "调用栈", "呼叫堆疊", "Zásobník volání", "Стек вызовов", "Stos wywołań"]),
    ("Assistant", ["Assistent", "Assistant", "Assistent", "Assistent", "Asistente", "Assistente", "Assistente", "助手", "助理", "Asistent", "Помощник", "Asystent"]),
    ("Editor", ["Editor", "Éditeur", "Editor", "Editor", "Editor", "Editor", "Editor", "编辑器", "編輯器", "Editor", "Редактор", "Edytor"]),
    ("Shell", ["Kommandozeile", "Console", "Shell", "Konsol", "Consola", "Console", "Console", "命令行", "命令列", "Konzole", "Консоль", "Konsola"]),
    ("Switch to simple mode", ["Zum einfachen Modus wechseln", "Passer en mode simple", "Naar eenvoudige modus", "An den einfache Modus wiesselen", "Cambiar al modo sencillo", "Mudar para o modo simples", "Passa alla modalità semplice", "切换到简单模式", "切換到簡易模式", "Přepnout na jednoduchý režim", "Перейти в простой режим", "Przełącz na tryb prosty"]),
    ("Simple", ["Einfach", "Simple", "Eenvoudig", "Einfach", "Sencillo", "Simples", "Semplice", "简单", "簡易", "Jednoduchý", "Простой", "Prosty"]),
    ("Switch to regular mode", ["Zum normalen Modus wechseln", "Passer en mode normal", "Naar gewone modus", "An den normale Modus wiesselen", "Cambiar al modo normal", "Mudar para o modo normal", "Passa alla modalità normale", "切换到常规模式", "切換到一般模式", "Přepnout na běžný režim", "Перейти в обычный режим", "Przełącz na tryb zwykły"]),
    ("Regular", ["Normal", "Normal", "Gewoon", "Normal", "Normal", "Normal", "Normale", "常规", "一般", "Běžný", "Обычный", "Zwykły"]),
    ("Change theme", ["Design wechseln", "Changer de thème", "Thema wisselen", "Design wiesselen", "Cambiar el tema", "Mudar o tema", "Cambia tema", "切换主题", "切換主題", "Změnit vzhled", "Сменить тему", "Zmień motyw"]),
    ("Theme", ["Design", "Thème", "Thema", "Design", "Tema", "Tema", "Tema", "主题", "主題", "Vzhled", "Тема", "Motyw"]),
    ("Auto", ["Automatisch", "Auto", "Automatisch", "Automatesch", "Automático", "Automático", "Automatico", "自动", "自動", "Automaticky", "Авто", "Automatyczny"]),
    ("Light", ["Hell", "Clair", "Licht", "Hell", "Claro", "Claro", "Chiaro", "浅色", "淺色", "Světlý", "Светлая", "Jasny"]),
    ("Dark", ["Dunkel", "Sombre", "Donker", "Däischter", "Oscuro", "Escuro", "Scuro", "深色", "深色", "Tmavý", "Тёмная", "Ciemny"]),
    ("Language", ["Sprache", "Langue", "Taal", "Sprooch", "Idioma", "Idioma", "Lingua", "语言", "語言", "Jazyk", "Язык", "Język"]),
    ("Increase font size", ["Schrift vergrößern", "Agrandir le texte", "Tekst groter", "Schrëft méi grouss", "Aumentar la letra", "Aumentar a fonte", "Ingrandisci il testo", "增大字号", "放大字型", "Zvětšit písmo", "Увеличить шрифт", "Powiększ czcionkę"]),
    ("Larger", ["Größer", "Plus grand", "Groter", "Méi grouss", "Más grande", "Maior", "Più grande", "增大", "放大", "Větší", "Крупнее", "Większa"]),
    ("Decrease font size", ["Schrift verkleinern", "Réduire le texte", "Tekst kleiner", "Schrëft méi kleng", "Reducir la letra", "Diminuir a fonte", "Riduci il testo", "减小字号", "縮小字型", "Zmenšit písmo", "Уменьшить шрифт", "Zmniejsz czcionkę"]),
    ("Smaller", ["Kleiner", "Plus petit", "Kleiner", "Méi kleng", "Más pequeño", "Menor", "Più piccolo", "减小", "縮小", "Menší", "Мельче", "Mniejsza"]),
    // ---- panels
    ("Name", ["Name", "Nom", "Naam", "Numm", "Nombre", "Nome", "Nome", "名称", "名稱", "Název", "Имя", "Nazwa"]),
    ("Value", ["Wert", "Valeur", "Waarde", "Wäert", "Valor", "Valor", "Valore", "值", "值", "Hodnota", "Значение", "Wartość"]),
    ("Type", ["Typ", "Type", "Type", "Typ", "Tipo", "Tipo", "Tipo", "类型", "型別", "Typ", "Тип", "Typ"]),
    ("No variables yet", ["Noch keine Variablen", "Pas encore de variables", "Nog geen variabelen", "Nach keng Variabelen", "Aún no hay variables", "Ainda não há variáveis", "Ancora nessuna variabile", "暂无变量", "尚無變數", "Zatím žádné proměnné", "Переменных пока нет", "Nie ma jeszcze zmiennych"]),
    ("No call is active", ["Kein Aufruf aktiv", "Aucun appel en cours", "Geen actieve aanroep", "Keen Opruff aktiv", "Ninguna llamada activa", "Nenhuma chamada ativa", "Nessuna chiamata attiva", "没有活动的调用", "沒有進行中的呼叫", "Žádné aktivní volání", "Нет активных вызовов", "Brak aktywnego wywołania"]),
    ("No errors", ["Keine Fehler", "Aucune erreur", "Geen fouten", "Keng Feeler", "Sin errores", "Sem erros", "Nessun errore", "没有错误", "沒有錯誤", "Žádné chyby", "Ошибок нет", "Brak błędów"]),
    ("Explanations of errors are not built yet.", ["Erklärungen zu Fehlern sind noch nicht eingebaut.", "Les explications d’erreurs ne sont pas encore disponibles.", "Uitleg bij fouten is nog niet ingebouwd.", "Erklärunge vu Feeler sinn nach net agebaut.", "Las explicaciones de errores aún no están disponibles.", "As explicações de erros ainda não estão disponíveis.", "Le spiegazioni degli errori non sono ancora disponibili.", "错误解释功能尚未实现。", "錯誤說明功能尚未完成。", "Vysvětlení chyb zatím není k dispozici.", "Объяснения ошибок пока не реализованы.", "Objaśnienia błędów nie są jeszcze dostępne."]),
    // ---- status bar
    ("Loading Python…", ["Python wird geladen…", "Chargement de Python…", "Python wordt geladen…", "Python gëtt gelueden…", "Cargando Python…", "Carregando o Python…", "Caricamento di Python…", "正在加载 Python…", "正在載入 Python…", "Načítá se Python…", "Загрузка Python…", "Wczytywanie Pythona…"]),
    ("Python is not available", ["Python ist nicht verfügbar", "Python n’est pas disponible", "Python is niet beschikbaar", "Python ass net verfügbar", "Python no está disponible", "O Python não está disponível", "Python non è disponibile", "Python 不可用", "無法使用 Python", "Python není k dispozici", "Python недоступен", "Python jest niedostępny"]),
    ("Ready", ["Bereit", "Prêt", "Gereed", "Prett", "Listo", "Pronto", "Pronto", "就绪", "就緒", "Připraveno", "Готово", "Gotowe"]),
    ("Running", ["Läuft", "Exécution", "Bezig", "Leeft", "Ejecutando", "Executando", "In esecuzione", "运行中", "執行中", "Běží", "Выполняется", "Działa"]),
    ("Debugging", ["Debuggen", "Débogage", "Debuggen", "Debuggen", "Depurando", "Depurando", "Debug in corso", "调试中", "偵錯中", "Ladění", "Отладка", "Debugowanie"]),
    ("Looking at an earlier step", ["Ansicht eines früheren Schritts", "Vue d’une étape précédente", "Eerdere stap bekijken", "Usiicht vun engem fréiere Schrëtt", "Viendo un paso anterior", "Vendo um passo anterior", "Vista di un passo precedente", "正在查看之前的步骤", "正在檢視先前的步驟", "Prohlížíte dřívější krok", "Просмотр предыдущего шага", "Podgląd wcześniejszego kroku"]),
    ("Stop to edit the program", ["Zum Bearbeiten erst Stopp drücken", "Arrêtez pour modifier le programme", "Stop eerst om te bewerken", "Fir z’änneren éischt Stopp drécken", "Detén para editar el programa", "Pare para editar o programa", "Ferma per modificare il programma", "停止后才能编辑", "停止後才能編輯", "Pro úpravy nejprve zastavte", "Для правки нажмите «Стоп»", "Zatrzymaj, aby edytować"]),
    ("Saved in this browser", ["In diesem Browser gespeichert", "Enregistré dans ce navigateur", "In deze browser opgeslagen", "An dësem Browser gespäichert", "Guardado en este navegador", "Salvo neste navegador", "Salvato in questo browser", "已保存在此浏览器中", "已儲存在此瀏覽器", "Uloženo v tomto prohlížeči", "Сохранено в этом браузере", "Zapisano w tej przeglądarce"]),
    ("Not saved", ["Nicht gespeichert", "Non enregistré", "Niet opgeslagen", "Net gespäichert", "Sin guardar", "Não salvo", "Non salvato", "未保存", "未儲存", "Neuloženo", "Не сохранено", "Niezapisane"]),
    ("Pre-alpha, partly usable · not a 1:1 copy of Thonny", ["Pre-Alpha, teilweise produktiv · keine 1:1-Kopie von Thonny", "Pré-alpha, partiellement utilisable · pas une copie 1:1 de Thonny", "Pre-alfa, deels bruikbaar · geen 1:1-kopie van Thonny", "Pre-Alpha, deelweis notzbar · keng 1:1-Kopie vun Thonny", "Pre-alfa, parcialmente utilizable · no es una copia 1:1 de Thonny", "Pré-alfa, parcialmente utilizável · não é uma cópia 1:1 do Thonny", "Pre-alpha, parzialmente utilizzabile · non è una copia 1:1 di Thonny", "预览版，部分可用 · 并非 Thonny 的 1:1 复刻", "預覽版，部分可用 · 並非 Thonny 的 1:1 複製品", "Pre-alfa, částečně použitelné · není to kopie Thonny 1:1", "Пре-альфа, работает частично · не копия Thonny 1:1", "Pre-alfa, częściowo użyteczne · to nie jest kopia Thonny 1:1"]),
    ("Planned, not built yet", ["Geplant, noch nicht eingebaut", "Prévu, pas encore disponible", "Gepland, nog niet ingebouwd", "Geplangt, nach net agebaut", "Previsto, aún no disponible", "Planejado, ainda não disponível", "Previsto, non ancora disponibile", "计划中，尚未实现", "規劃中，尚未完成", "Plánováno, zatím chybí", "Запланировано, пока не готово", "Planowane, jeszcze niedostępne"]),
    // ---- screen readers
    ("Shell input", ["Eingabe in der Kommandozeile", "Saisie dans la console", "Invoer in de shell", "Agab an der Konsol", "Entrada de la consola", "Entrada do console", "Input della console", "命令行输入", "命令列輸入", "Vstup konzole", "Ввод в консоли", "Wejście konsoli"]),
    ("Program code", ["Programmcode", "Code du programme", "Programmacode", "Programmcode", "Código del programa", "Código do programa", "Codice del programma", "程序代码", "程式碼", "Kód programu", "Код программы", "Kod programu"]),
    ("Symbols", ["Zeichen", "Symboles", "Tekens", "Zeechen", "Símbolos", "Símbolos", "Simboli", "符号", "符號", "Znaky", "Символы", "Znaki"]),
    ("Toolbar", ["Werkzeugleiste", "Barre d’outils", "Werkbalk", "Geschirleescht", "Barra de herramientas", "Barra de ferramentas", "Barra degli strumenti", "工具栏", "工具列", "Panel nástrojů", "Панель инструментов", "Pasek narzędzi"]),
    ("Breakpoint on line", ["Haltepunkt in Zeile", "Point d’arrêt à la ligne", "Onderbrekingspunt op regel", "Haltepunkt an der Zeil", "Punto de interrupción en la línea", "Ponto de parada na linha", "Punto di interruzione alla riga", "断点所在行", "中斷點所在行", "Bod přerušení na řádku", "Точка останова в строке", "Punkt przerwania w wierszu"]),
    ("Hide keyboard", ["Tastatur ausblenden", "Masquer le clavier", "Toetsenbord verbergen", "Tastatur verstoppen", "Ocultar el teclado", "Ocultar o teclado", "Nascondi la tastiera", "收起键盘", "收起鍵盤", "Skrýt klávesnici", "Скрыть клавиатуру", "Ukryj klawiaturę"]),
    // ---- messages
    ("Replace the current program? Changes that were not saved are lost.", ["Das aktuelle Programm ersetzen? Nicht gespeicherte Änderungen gehen verloren.", "Remplacer le programme actuel ? Les modifications non enregistrées seront perdues.", "Huidig programma vervangen? Niet-opgeslagen wijzigingen gaan verloren.", "Dat aktuellt Programm ersetzen? Net gespäichert Ännerunge gi verluer.", "¿Reemplazar el programa actual? Se perderán los cambios sin guardar.", "Substituir o programa atual? As alterações não salvas serão perdidas.", "Sostituire il programma corrente? Le modifiche non salvate andranno perse.", "替换当前程序吗？未保存的更改将会丢失。", "要取代目前的程式嗎？未儲存的變更將會遺失。", "Nahradit aktuální program? Neuložené změny budou ztraceny.", "Заменить текущую программу? Несохранённые изменения пропадут.", "Zastąpić bieżący program? Niezapisane zmiany przepadną."]),
    ("Your program is not being kept in this browser. Use Save before you close the page.", ["Dein Programm wird in diesem Browser nicht aufbewahrt. Vor dem Schließen bitte speichern.", "Ce navigateur ne conserve pas votre programme. Enregistrez-le avant de fermer la page.", "Je programma wordt niet in deze browser bewaard. Sla het op voordat je de pagina sluit.", "Däi Programm gëtt an dësem Browser net gehalen. Späicher virum Zoumaachen.", "Este navegador no conserva tu programa. Guárdalo antes de cerrar la página.", "Este navegador não está guardando seu programa. Salve antes de fechar a página.", "Questo browser non conserva il programma. Salvalo prima di chiudere la pagina.", "此浏览器没有保存你的程序。关闭页面前请先保存。", "此瀏覽器沒有保留你的程式。關閉頁面前請先儲存。", "Prohlížeč váš program neuchovává. Před zavřením stránky ho uložte.", "Браузер не сохраняет вашу программу. Сохраните её перед закрытием страницы.", "Przeglądarka nie przechowuje programu. Zapisz go przed zamknięciem strony."]),
    ("The browser refused the download.", ["Der Browser hat das Speichern abgelehnt.", "Le navigateur a refusé le téléchargement.", "De browser heeft het downloaden geweigerd.", "De Browser huet d’Späicheren ofgeleent.", "El navegador rechazó la descarga.", "O navegador recusou o download.", "Il browser ha rifiutato il download.", "浏览器拒绝了下载。", "瀏覽器拒絕下載。", "Prohlížeč odmítl stažení.", "Браузер отклонил загрузку.", "Przeglądarka odrzuciła pobieranie."]),
    ("The file could not be read.", ["Die Datei konnte nicht gelesen werden.", "Impossible de lire le fichier.", "Het bestand kon niet worden gelezen.", "De Fichier konnt net gelies ginn.", "No se pudo leer el archivo.", "Não foi possível ler o arquivo.", "Impossibile leggere il file.", "无法读取文件。", "無法讀取檔案。", "Soubor se nepodařilo přečíst.", "Не удалось прочитать файл.", "Nie udało się odczytać pliku."]),
    ("The file is too large for the editor (more than 1 MB).", ["Die Datei ist zu groß für den Editor (mehr als 1 MB).", "Le fichier est trop volumineux pour l’éditeur (plus de 1 Mo).", "Het bestand is te groot voor de editor (meer dan 1 MB).", "De Fichier ass ze grouss fir den Editor (méi wéi 1 MB).", "El archivo es demasiado grande para el editor (más de 1 MB).", "O arquivo é grande demais para o editor (mais de 1 MB).", "Il file è troppo grande per l’editor (più di 1 MB).", "文件太大，编辑器无法打开（超过 1 MB）。", "檔案太大，編輯器無法開啟（超過 1 MB）。", "Soubor je pro editor příliš velký (více než 1 MB).", "Файл слишком большой для редактора (более 1 МБ).", "Plik jest za duży dla edytora (ponad 1 MB)."]),
    ("The command could not be sent to Python.", ["Der Befehl konnte nicht an Python gesendet werden.", "La commande n’a pas pu être envoyée à Python.", "De opdracht kon niet naar Python worden gestuurd.", "De Befeel konnt net u Python geschéckt ginn.", "No se pudo enviar la orden a Python.", "Não foi possível enviar o comando ao Python.", "Impossibile inviare il comando a Python.", "无法将命令发送给 Python。", "無法將指令傳送給 Python。", "Příkaz se nepodařilo odeslat Pythonu.", "Не удалось передать команду в Python.", "Nie udało się wysłać polecenia do Pythona."]),
    ("Python could not be answered", ["Python konnte keine Antwort erhalten", "Impossible de répondre à Python", "Python kon geen antwoord krijgen", "Python konnt keng Äntwert kréien", "No se pudo responder a Python", "Não foi possível responder ao Python", "Impossibile rispondere a Python", "无法向 Python 发送应答", "無法回應 Python", "Pythonu se nepodařilo odpovědět", "Не удалось ответить Python", "Nie udało się odpowiedzieć Pythonowi"]),
    ("Python stopped working. Press Stop to restart it.", ["Python reagiert nicht mehr. Mit Stopp neu starten.", "Python ne répond plus. Appuyez sur Arrêter pour le redémarrer.", "Python werkt niet meer. Druk op Stoppen om opnieuw te starten.", "Python reagéiert net méi. Mat Stopp nei starten.", "Python dejó de funcionar. Pulsa Detener para reiniciarlo.", "O Python parou de funcionar. Pressione Parar para reiniciar.", "Python ha smesso di funzionare. Premi Ferma per riavviarlo.", "Python 已停止工作。按“停止”重新启动。", "Python 已停止運作。按「停止」重新啟動。", "Python přestal fungovat. Restartujte ho tlačítkem Stop.", "Python перестал работать. Нажмите «Стоп», чтобы перезапустить.", "Python przestał działać. Naciśnij Stop, aby uruchomić ponownie."]),
    ("(older output was removed)", ["(ältere Ausgabe wurde entfernt)", "(les anciennes sorties ont été supprimées)", "(oudere uitvoer is verwijderd)", "(eeler Ausgab gouf ewechgeholl)", "(se eliminó la salida más antigua)", "(a saída mais antiga foi removida)", "(l’output meno recente è stato rimosso)", "（较早的输出已删除）", "（較早的輸出已移除）", "(starší výstup byl odstraněn)", "(старый вывод удалён)", "(starsze wyjście zostało usunięte)"]),
    ("Python was restarted.", ["Python wurde neu gestartet.", "Python a été redémarré.", "Python is opnieuw gestart.", "Python gouf nei gestart.", "Python se ha reiniciado.", "O Python foi reiniciado.", "Python è stato riavviato.", "Python 已重新启动。", "Python 已重新啟動。", "Python byl restartován.", "Python перезапущен.", "Python został uruchomiony ponownie."]),
    ("The Python runtime is not installed on this server.", ["Die Python-Laufzeit ist auf diesem Server nicht installiert.", "L’environnement Python n’est pas installé sur ce serveur.", "De Python-omgeving is niet op deze server geïnstalleerd.", "D’Python-Ëmfeld ass op dësem Server net installéiert.", "El entorno de Python no está instalado en este servidor.", "O ambiente Python não está instalado neste servidor.", "L’ambiente Python non è installato su questo server.", "此服务器上未安装 Python 运行环境。", "此伺服器未安裝 Python 執行環境。", "Na tomto serveru není nainstalováno prostředí Pythonu.", "На этом сервере не установлена среда Python.", "Na tym serwerze nie zainstalowano środowiska Python."]),
    ("input() and debugging need cross-origin isolation. Reload the page once.", ["input() und Debuggen brauchen Cross-Origin-Isolation. Bitte die Seite einmal neu laden.", "input() et le débogage nécessitent l’isolation cross-origin. Rechargez la page une fois.", "input() en debuggen hebben cross-origin-isolatie nodig. Laad de pagina één keer opnieuw.", "input() an Debuggen brauche Cross-Origin-Isolatioun. Lued d’Säit eng Kéier nei.", "input() y la depuración necesitan aislamiento de origen cruzado. Recarga la página una vez.", "input() e a depuração precisam de isolamento de origem cruzada. Recarregue a página uma vez.", "input() e il debug richiedono l’isolamento cross-origin. Ricarica la pagina una volta.", "input() 和调试需要跨源隔离。请重新加载一次页面。", "input() 和偵錯需要跨來源隔離。請重新載入頁面一次。", "input() a ladění vyžadují izolaci cross-origin. Načtěte stránku jednou znovu.", "Для input() и отладки нужна cross-origin изоляция. Перезагрузите страницу один раз.", "input() i debugowanie wymagają izolacji cross-origin. Odśwież stronę raz."]),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{LANGUAGE_MENU, MENUS, toolbar};
    use crate::{CommandId, PanelId, UiMode};
    use std::collections::HashSet;

    #[test]
    fn every_command_menu_group_and_panel_has_a_text_in_every_language() {
        let keys = CommandId::ALL
            .iter()
            .flat_map(|command| [command.label(), command.caption()])
            .chain(MENUS.iter().map(|menu| menu.title))
            .chain([LANGUAGE_MENU.title])
            .chain(toolbar(UiMode::Regular).iter().map(|group| group.title))
            .chain(
                [PanelId::Editor, PanelId::Shell, PanelId::Variables, PanelId::Stack, PanelId::Assistant]
                    .map(PanelId::title),
            );
        for key in keys {
            assert!(TABLE.iter().any(|(english, _)| *english == key), "no translations for {key:?}");
        }
    }

    #[test]
    fn the_table_has_no_gaps_or_double_keys() {
        let mut keys = HashSet::new();
        for (english, texts) in TABLE {
            assert!(keys.insert(english), "{english:?} twice");
            assert!(texts.iter().all(|text| !text.trim().is_empty()), "empty text for {english:?}");
        }
    }

    #[test]
    fn every_language_has_its_own_column() {
        let columns: HashSet<_> = Language::ALL.iter().filter_map(|language| language.column()).collect();
        assert_eq!(columns.len(), Language::ALL.len() - 1);
        assert_eq!(tr(Language::English, "Ready"), "Ready");
        assert_eq!(tr(Language::German, "Ready"), "Bereit");
        assert_eq!(tr(Language::Polish, "Ready"), "Gotowe");
        assert_eq!(tr(Language::German, "no such key"), "no such key");
    }

    #[test]
    fn the_stored_names_of_earlier_versions_still_read() {
        for (stored, language) in [("\"german\"", Language::German), ("\"english\"", Language::English)] {
            assert_eq!(serde_json::from_str::<Language>(stored).ok(), Some(language));
        }
    }
}
