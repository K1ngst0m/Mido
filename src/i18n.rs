//! Only host text carries a message ID. Guest names and user text stay literal.
//! The final separator allows a formatted numeric suffix without parsing it.
use std::{borrow::Cow, collections::HashMap, sync::LazyLock};

struct Message {
    id: &'static str,
    en: &'static str,
    ja: &'static str,
    zh: &'static str,
    ru: &'static str,
}

macro_rules! catalog {
    ($($id:ident => $en:literal, $ja:literal, $zh:literal, $ru:literal;)+) => {
        $(#[allow(dead_code)] pub const $id:&str=concat!("\x1f",stringify!($id),"\x1e");)+
        const MESSAGES:&[Message]=&[$(Message{id:$id,en:$en,ja:$ja,zh:$zh,ru:$ru},)+];
    }
}

// Legacy key names have no context. Keep the first ID for shared English
// labels. Callers that know the context use the corresponding ID directly.
pub fn binding(english: &str) -> &str {
    static IDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
        let mut ids = HashMap::new();
        for message in MESSAGES {
            ids.entry(message.en).or_insert(message.id);
        }
        ids
    });
    IDS.get(english).copied().unwrap_or(english)
}

pub struct Catalog {
    english_art: bool,
    values: HashMap<&'static str, String>,
    legacy: HashMap<String, String>,
}
impl Catalog {
    pub fn new(locale: &str, legacy: HashMap<String, String>) -> Self {
        let language = locale.split(['-', '_']).next().unwrap_or("en");
        let values = MESSAGES
            .iter()
            .map(|m| {
                let key = &m.id[1..m.id.len() - 1];
                let default = match language {
                    "zh" if !m.zh.is_empty() => m.zh,
                    "ja" if !m.ja.is_empty() => m.ja,
                    "ru" => m.ru,
                    _ => m.en,
                };
                let value = legacy
                    .get(key)
                    .or_else(|| legacy.get(m.en))
                    .map(String::as_str)
                    .unwrap_or(default);
                (m.id, value.to_owned())
            })
            .collect();
        Self {
            values,
            legacy,
            english_art: !matches!(language, "ja" | "zh" | "ru"),
        }
    }
    pub fn use_english_art(&self, key: &str) -> bool {
        self.english_art && !self.custom(key)
    }
    pub fn custom(&self, key: &str) -> bool {
        self.legacy.contains_key(key)
            || MESSAGES.iter().any(|m| {
                m.id == key
                    && (self.legacy.contains_key(m.en)
                        || self.legacy.contains_key(&key[1..key.len() - 1]))
            })
    }
    pub fn get<'a>(&'a self, s: &'a str) -> Cow<'a, str> {
        if let Some(v) = self.values.get(s) {
            return Cow::Borrowed(v);
        }
        if !s.contains('\x1f') {
            return Cow::Borrowed(self.legacy.get(s).map(String::as_str).unwrap_or(s));
        }
        let mut out = String::new();
        let mut tail = s;
        while let Some(pos) = tail.find('\x1f') {
            let Some(end) = tail[pos..].find('\x1e') else {
                break;
            };
            let id = &tail[pos..=pos + end];
            out.push_str(&tail[..pos]);
            out.push_str(self.values.get(id).map(String::as_str).unwrap_or(id));
            tail = &tail[pos + end + 1..];
        }
        out.push_str(tail);
        Cow::Owned(out)
    }
}

catalog! {
    IV_SYSTEM_SETTINGS => "System Settings", "システム設定", "系统设置", "Настройки системы";
    IV_GAME_PAUSED => "Game paused", "ポーズ中", "已暂停", "Пауза";
    IV_BACK_TO_SETTINGS => "Back to settings", "設定に戻る", "返回设置", "К настройкам";
    IV_FONT_RENDERING => "Font Rendering", "フォント表示", "字体渲染", "Шрифт";
    IV_FONT_ORIGINAL => "Original", "オリジナル", "原版", "Оригинал";
    IV_FONT_SMOOTH => "Smooth", "なめらか", "平滑", "Сглаживание";
    IV_FONT_HELP => "Smooth softens edges and adjusts spacing in English menu text.", "英字の輪郭をなめらかにして、文字間隔を調整します。", "平滑模式会柔化英文菜单的文字边缘，并调整字距。", "Сглаживает края букв и меняет интервалы в английском меню.";
    IV_ALIGNMENT => "Show alignment", "属性を表示", "显示阵营", "Мировоззрение";
    IV_ALIGNMENT_HELP => "Show your current alignment in Camp.", "キャンプで現在の属性を表示します。", "在营地显示当前阵营。", "Показывать мировоззрение в лагере.";
    IV_VOICE_LANGUAGE => "Voice language", "音声言語", "语音语言", "Язык озвучки";
    IV_HD_TEXTURES => "HD textures", "HD テクスチャ", "高清贴图", "HD-текстуры";
    IV_BUTTON_ICONS => "Button icons", "ボタン表示", "按键图标", "Значки кнопок";
    MOD_BROWSE => "Browse with controller", "コントローラーで選択", "用手柄选择文件", "Выбрать геймпадом";
    MOD_PROFILE_FOLDER => "Game Mods folder", "ゲームの Mod フォルダー", "游戏 Mod 文件夹", "Папка модов";
    MOD_BROWSE_HINT => "Select a folder to browse local files.", "フォルダーを選択してください。", "选择文件夹查看本机文件。", "Выберите папку с файлами.";
    MOD_USE_FOLDER => "Use this folder", "このフォルダーを使用", "使用此文件夹", "Использовать папку";
    MOD_EMPTY => "No mod files here. Go back to choose another folder.", "ファイルがありません。別のフォルダーを選択してください。", "没有可用的模组文件，请返回选择其他文件夹。", "Модов нет. Вернитесь и выберите другую папку.";
    MOD_MANAGE => "Manage mods", "MODの管理", "管理模组", "Управление модами";
    MOD_EXAMPLES => "Included mods", "付属のMOD", "内置模组", "Встроенные моды";
    MOD_CONFLICT => "Mod conflict", "MODの競合", "模组冲突", "Конфликт модов";
    MOD_DISABLE_ONE => "Turn one off and retry", "片方を無効にして再試行", "关闭其中一个再重试", "Отключите один и повторите";
    MOD_DEPENDENCY => "Load required mod first", "必要なMODを先に読み込み", "先加载所需模组", "Сначала загрузите нужный мод";
    MOD_INSTALL_DEP => "Install required mod", "必要なMODを追加", "安装所需模组", "Установите нужный мод";
    MOD_ENABLE_DEP => "Enable required mod", "必要なMODを有効に", "启用所需模组", "Включите нужный мод";
    MOD_LOCALE_DEP => "Check mod text language", "MODの言語を確認", "模组语言不匹配", "Проверьте язык мода";
    MOD_SELF_DEP => "Mod requires itself", "同じMODは選択できません", "无法加载模组", "Мод зависит от себя";
    MOD_ORDER => "Change load order", "読み込み順の変更", "调整加载顺序", "Порядок загрузки";
    MOD_ORDER_PICK => "Choose a mod to move. Load required mods first.", "移動するMODを選択。必要なMODは先に読み込みます。", "选择要移动的模组。先加载所需模组。", "Выберите мод. Загрузите зависимости первыми.";
    MOD_ORDER_TO => "Choose its new position. Go back to cancel the move.", "移動先を選択。戻ると移動を取り消します。", "选择新位置，返回可取消移动。", "Укажите новое место. Вернитесь для отмены.";
    MOD_ORDER_RESET => "Reset load order", "読み込み順を戻す", "恢复加载顺序", "Сбросить порядок";
    MOD_CHECK_ORDER => "Check load order", "読み込み順を確認", "检查加载顺序", "Проверьте порядок загрузки";
    MOD_UPDATE => "Update", "更新", "更新", "Обновить";
    MOD_DELETE => "Uninstall mod", "MODを削除", "卸载模组", "Удалить мод";
    MOD_REVIEW => "Review changes", "変更を確認", "核对更改", "Проверить изменения";
    MOD_UNDO => "Undo change", "変更を取り消す", "撤销更改", "Отменить изменение";
    MOD_NEXT => "After restart", "再起動後", "重启后", "После перезапуска";
    MOD_NOW => "In use", "使用中", "生效中", "Используется";
    MOD_NEW => "New", "新規", "新增", "Новое";
    MOD_ADD => "Add to profile", "追加", "添加到配置", "Добавить в профиль";
    MOD_REMOVE_HINT => "Only the installed copy is removed. Your saves and source files stay intact.", "インストールしたコピーのみ削除します。セーブと元ファイルは残ります。", "只删除安装的副本，保留存档和原文件。", "Удалится только установленная копия. Исходные файлы и сохранения останутся.";
    MOD_STAGED => "Review pending changes, then apply and restart.", "変更を確認して適用後に再起動します。", "请核对待生效的更改，再应用并重启。", "Проверьте изменения, примените их и перезапустите игру.";
    MOD_AUTOMATIC => "Choose an archive. A matching package ID updates the installed version.", "同じ ID のパッケージを選ぶと更新します。", "选择压缩包。相同 ID 会更新已有版本。", "Выберите архив. Пакет с тем же ID обновит установленную версию.";
    MOD_BUILTIN_HINT => "Included with this game. Review before adding.", "付属のMODを確認して追加します。", "游戏自带的模组，确认后添加。", "Входит в игру. Проверьте перед добавлением.";
    MOD_INACTIVE => "Installed, inactive", "未使用", "已安装，未生效", "Установлен, выключен";
    MOD_SKIPPED_LOCALE => "Skipped for the current text language.", "現在の言語では使用しません。", "当前文本语言与此模组不匹配。", "Пропущен из-за языка текста.";
    MOD_NO_CHANGE => "Previous settings kept", "変更は保存されていません", "已保留原配置", "Сохранены прежние настройки";
    MOD_PACK_SWITCH => "Only one base pack can be active. The previous pack stays installed.", "基本パックは1つのみ有効です。以前のパックも残ります。", "基础包只能启用一个，原有包会保留。", "Активен только один основной набор. Старый остаётся на диске.";
    MOD_EMPTY_PACK => "All categories are off. No replacements will be used.", "全分類が無効のため、置き換えはありません。", "所有分类已关闭，此包不会替换贴图。", "Все категории выключены. Замены отключены.";
    MOD_PENDING_HINT => "Only applied changes are saved. Go back to discard.", "適用した変更のみ保存します。戻ると取り消します。", "仅保存已应用的更改，返回将放弃更改。", "Сохраняются применённые изменения. Вернитесь для отмены.";
    IV_INSTALL_MOD => "Install mod", "MODをインストール", "安装模组", "Установить мод";
    IV_MOD_PACKAGES => "Mod packages", "MODパッケージ", "模组包", "Пакеты модов";
    IV_PS_NORMAL => "PS normal", "PS 通常", "PS 通常", "PS обычные";
    IV_PS_FLIPPED => "PS flipped", "PS 入れ替え", "PS 交换", "PS обратные";
    IV_DEFAULT => "Default", "デフォルト", "原版", "Стандарт";
    IV_INSTALLED => "Installed", "インストール済み", "已安装", "Установлено";
    IV_NOT_INSTALLED => "Not installed", "未インストール", "未安装", "Не установлено";
    IV_FOLLOW_LAUNCHER => "Follow launcher", "ランチャーに合わせる", "跟随启动器", "Как в лаунчере";
    IV_3D_RESOLUTION => "3D resolution", "3D 解像度", "3D 分辨率", "Разрешение 3D";
    IV_CONTROLS => "Controls", "操作方法", "操作", "Управление";
    IV_CONTROL_BINDINGS => "Control bindings", "キー設定", "按键设置", "Назначить кнопки";
    IV_SHOW_CONTROLS => "Show controls", "操作表示", "显示操作", "Показать кнопки";
    IV_TOUCH_SCREEN => "Touch screen", "タッチ画面", "触屏", "Сенсорный экран";
    IV_SETTINGS => "Settings", "設定", "设置", "Настройки";
    IV_VOLUME => "Volume", "音量", "音量", "Громкость";
    IV_DISPLAY => "Display", "画面表示", "显示", "Экран";
    IV_WINDOWED => "Windowed", "ウィンドウ", "窗口", "В окне";
    IV_CHANGES_TAKE_EFFECT_ON_THE => "Changes take effect on the next launch.", "次回の起動時に設定を適用します。", "下次启动时应用设置。", "Изменения вступят в силу после перезапуска.";
    IV_TURN_PACKAGES_ON_OR_OFF => "Turn packages on or off. Apply to restart.", "MODを選択し、適用して再起動します。", "选择要启用的模组，应用后重启游戏。", "Включите или выключите пакеты и примените изменения.";
    IV_CHOOSE_THE_INTERFACE_LANGUAGE_RESTART => "Choose the interface language. Restart to apply.", "表示言語を選択して再起動します。", "选择界面语言，重启后生效。", "Выберите язык интерфейса и перезапустите игру.";
    IV_OTHER_LANGUAGES_REQUIRE_A_MATCHING => "Other languages require a matching game text package.", "他の言語には対応する言語パックが必要です。", "其他语言需要对应的游戏文本包。", "Для других языков нужен пакет перевода.";
    IV_INSTALL_AND_MANAGE_PACKS_HERE => "Install and manage packs. Choose when to enable HD textures.", "パックの管理と HD 表示の設定を行います。", "安装和管理贴图包，按需启用高清贴图。", "Управление наборами и включение HD-текстур.";
    IV_JAPANESE_VOICES_AND_MOVIES_REQUIRE => "Japanese voices and movies require Undub.", "日本語音声とムービーには Undub が必要です。", "日语语音和动画需要 Undub。", "Для японских голосов и видео нужен Undub.";
    IV_USE_THE_SMT_IV_HD => "Use the selected texture pack. Restart to apply changes.", "テクスチャパックを使用します。次回起動時に適用します。", "使用贴图包，下次启动时生效。", "Использовать выбранный набор после перезапуска.";
    IV_NORMAL_CONFIRMS_WITH_CIRCLE_FLIPPED => "Normal confirms with Circle, flipped with Cross. Restart to apply.", "通常は O で決定、入れ替えは X で決定します。", "通常模式用 O 确定，交换模式用 X 确定。重启后生效。", "Подтверждение кругом или крестом. Требуется перезапуск.";
    IV_CHOOSE_A_MOD_ZIP_UNDUB => "Choose a mod ZIP, Undub or PlayStation button archive.", "MOD ZIP、Undub、PS ボタンを選択してください。", "选择模组 ZIP、Undub 或 PS 按键包。", "Выберите ZIP с модом, Undub или кнопками PlayStation.";
    IV_INSTALL_MODS_OR_CHOOSE_VOICES => "Install mods or choose voices, textures and button icons.", "MOD、音声、テクスチャ、ボタン表示を設定します。", "安装模组或设置语音、贴图和按键图标。", "Установка модов, озвучки, текстур и значков кнопок.";
    IV_SAVE_SETTINGS_AND_RETURN_TO => "Save settings and return to the game.", "設定を保存してゲームに戻ります。", "保存设置并返回游戏。", "Сохранить настройки и вернуться в игру.";
    IV_ENTER_SELECT_ESC_BACK => "Enter   Select      Esc   Back", "Enter   決定      Esc   戻る", "回车   选择      Esc   返回", "Enter   Выбор      Esc   Назад";

    BOOK_OLD => "Old", "登録済み", "原记录", "Старое";
    REGISTER_ALL => "Register all", "一括登録", "全部登记", "Записать всех";
    REGISTERED_DATA => "Registered data", "登録データ", "已登记数据", "Записи";
    ALL_DEMONS => "All Demons", "全悪魔", "全部恶魔", "Все демоны";
    REGISTERED => "Registered", "登録済み", "已登记", "Записано";
    SUMMON_COST => "Summon cost", "召喚費用", "召唤费用", "Цена призыва";
    GEAR_SWORD => "Sword", "剣", "剑", "Меч";
    GEAR_BULLET => "Bullet", "弾丸", "子弹", "Пуля";
    GEAR_HEAD => "Head", "頭", "头部", "Голова";
    GEAR_BODY => "Body", "上半身", "身体", "Тело";
    GEAR_ACCESSORY => "Acc.", "装飾", "饰品", "Акс.";
    FIRST_SLOT => "1st", "先頭", "首位", "1-й";
    FUSION_LIMIT => "Fusion limit", "合体上限", "合体等级上限", "Лимит слияния";
    FOLLOW_VOICE => "Match voice", "ボイスに合わせる", "跟随语音", "Как озвучка";
    LANGUAGE_EN => "English", "英語", "英语", "Английский";
    LANGUAGE_JA => "Japanese", "日本語", "日语", "Японский";
    LANGUAGE_ZH_HANS => "Simplified Chinese", "簡体字中国語", "简体中文", "Китайский упрощ.";
    LANGUAGE_KO => "Korean", "韓国語", "韩语", "Корейский";
    LANGUAGE_DE => "German", "ドイツ語", "德语", "Немецкий";
    LANGUAGE_FR => "French", "フランス語", "法语", "Французский";
    LANGUAGE_ES => "Spanish", "スペイン語", "西班牙语", "Испанский";
    LANGUAGE_IT => "Italian", "イタリア語", "意大利语", "Итальянский";
    LANGUAGE_RU => "Russian", "ロシア語", "俄语", "Русский";
    PACKAGE_REQUIRED => "Install a matching text package or select English.", "対応する言語パックを導入するか英語を選択してください。", "请安装对应语言包或选择英语。", "Установите перевод или выберите английский язык.";
    DONOR_FORMAT => "Unrecognized Japanese donor format. Choose a CIA, 3DS or CCI file.", "ファイル形式を認識できません。日本版の CIA・3DS・CCI ファイルを選んでください。", "无法识别日版文件格式。请选择 CIA、3DS 或 CCI 文件。", "Неизвестный формат японской игры. Выберите CIA, 3DS или CCI.";
    DONOR_ENCRYPTED => "Choose a decrypted Japanese base game.", "復号済みの日本版本編を選んでください。", "请选择已解密的日版游戏本篇。", "Выберите расшифрованную японскую игру.";
    DONOR_DAMAGED => "The Japanese game is incomplete or damaged.", "日本版のゲームデータが不足しているか、破損しています。", "日版游戏数据不完整或已损坏。", "Японская версия неполна или повреждена.";
    BASE_DAMAGED => "The USA v2 game is incomplete or modified.", "北米版 v2 のゲームデータが不足しているか、変更されています。", "美版 v2 游戏数据不完整或已被修改。", "Версия USA v2 неполна или изменена.";
    DONOR_READ => "Cannot read Japanese donor", "日本版ファイルを読み込めません", "无法读取日版游戏文件", "Не удалось прочитать японскую игру";
    DONOR_WRONG_SLOT => "Use the Japanese game with --jp-donor and the USA v2 game with --game", "日本版は --jp-donor、美版 v2 は --game で指定してください。", "请用 --jp-donor 指定日版，用 --game 指定美版 v2。", "Укажите японскую игру в --jp-donor и USA v2 в --game";
    KEY_ESCAPE => "Escape", "Esc", "Esc", "Esc";
    KEY_TAB => "Tab", "Tab", "Tab", "Tab";
    KEY_BACKSPACE => "Backspace", "後退キー", "退格", "Backspace";
    KEY_DELETE => "Delete", "削除", "删除", "Delete";
    KEY_LSHIFT => "Left Shift", "左 Shift", "左 Shift", "Левый Shift";
    KEY_RSHIFT => "Right Shift", "右 Shift", "右 Shift", "Правый Shift";
    KEY_LCTRL => "Left Ctrl", "左 Ctrl", "左 Ctrl", "Левый Ctrl";
    KEY_RCTRL => "Right Ctrl", "右 Ctrl", "右 Ctrl", "Правый Ctrl";
    CHANGED_SKILL => "Changed skill", "変化後のスキル", "变化后的技能", "Навык изменён";
    SAFE_MODE => "Unavailable in safe mode", "セーフモードでは使用できません", "安全模式下不可用", "Недоступно в безопасном режиме";
    ANALYZE => "ANALYZE", "分析", "分析", "АНАЛИЗ";
    ACCESSORY => "Accessory", "アクセサリ", "饰品", "Аксессуар";
    ACTIVATING => "Activating...", "起動中…", "正在启动…", "Активация...";
    ACTIVE => "Active", "進行中", "进行中", "Активно";
    ADD_ON_CONTENT => "Add-On Content", "追加コンテンツ", "追加内容", "Дополнения";
    ADJUST => "Adjust", "調整", "调整", "Настроить";
    AFFINITY => "Affinity", "適性", "适性", "Сродство";
    AG => "Ag", "速", "速", "Лв";
    ALL => "All", "すべて", "全部", "Все";
    ALL_ITEMS => "All Items", "全アイテム", "全部道具", "Все предметы";
    ALL_FILES => "All files", "すべてのファイル", "所有文件", "Все файлы";
    ALLOT => "Allot", "割り振り", "分配", "Распределить";
    ALMIGHTY => "Almighty", "万能", "万能", "Всемог.";
    AMMO => "Ammo", "弾丸", "弹药", "Патроны";
    ANALYZE_LABEL => "Analyze", "アナライズ", "分析", "Анализ";
    APP_POINTS => "App Points", "アプリポイント", "应用点数", "Очки приложений";
    APPLY_AND_RESTART => "Apply and restart", "適用して再起動", "应用并重启", "Применить и перезапустить";
    APPLY_MODS_AND_RESTART => "Apply mods and restart", "MODを適用して再起動", "应用模组并重启", "Применить моды и перезапустить";
    APPLY_MODS_PROMPT => "Apply mods?", "MODを適用しますか？", "要应用模组吗？", "Применить моды?";
    APPRAISAL => "Appraisal", "鑑定", "鉴定", "Оценка";
    ARMOR => "Armor", "防具", "防具", "Броня";
    ASPECT_RATIO => "Aspect ratio", "画面比率", "画面比例", "Формат экрана";
    HIT_CRITICAL => "Critical!", "クリティカル！", "暴击！", "Крит.!";
    HIT_WEAK => "Weak!", "弱点！", "弱点！", "Слабость!";
    HIT_BLOCK => "Block!", "無効！", "无效！", "Блок!";
    HIT_SMIRK => "Smirk!", "ニヤリ！", "得意！", "Ухмылка!";
    HIT_MISS => "Miss!", "ミス！", "未命中！", "Мимо!";
    ASSIST => "Assist", "アシスト", "支援", "Помощь";
    ATTACK => "Attack", "攻撃", "攻击", "Атака";
    AUDIO_SETTINGS => "Audio Settings", "サウンド設定", "声音设置", "Звук";
    AUTO => "Auto", "オート", "自动", "Авто";
    STOP_AUTO => "Stop Auto", "オート解除", "取消自动", "Стоп";
    AUTO_ITEM => "Auto-Item", "自動アイテム", "自动使用道具", "Автопредмет";
    AUTO_LIFE_AID => "Auto-Life Aid", "勝利の小息吹", "胜利小息吹", "Автолечение";
    AUTO_MANA_AID => "Auto-Mana Aid", "勝利の小チャクラ", "胜利小查克拉", "Автомана";
    BGM_VOLUME => "BGM Volume", "BGM音量", "音乐音量", "Музыка";
    BACK => "Back", "戻る", "返回", "Назад";
    BACK_UP_SAVE_FILES => "Back up save files", "セーブデータをバックアップ", "备份存档", "Создать резервную копию";
    BACKGROUND => "Background", "背景", "背景", "Фон";
    BACKSPACE_DELETE => "Backspace   Delete", "Backspace   削除", "Backspace   删除", "Backspace   Удалить";
    BACKUP_IS_MISSING_OR_DAMAGED => "Backup is missing or damaged", "バックアップが見つからないか破損しています", "备份丢失或已损坏", "Копия отсутствует или повреждена";
    BASIC_FUSION => "Basic fusion", "通常合体", "普通合体", "Простое слияние";
    BOUGHT => "Bought", "取得済", "已购买", "Куплено";
    BUY => "Buy", "購入", "购买", "Купить";
    CHAOS => "CHAOS", "カオス", "混沌", "ХАОС";
    CAMERA => "Camera", "カメラ", "视角", "Камера";
    CAMERA_FREE => "Free", "フリー", "自由", "Свободная";
    CAMERA_CLASSIC => "Classic", "クラシック", "经典", "Классика";
    CAMERA_SENSITIVITY => "Mouse sensitivity", "マウス感度", "鼠标灵敏度", "Чувствительность";
    CAMERA_INVERT => "Invert mouse Y", "マウス上下反転", "反转鼠标 Y 轴", "Инверсия мыши по Y";
    CAMERA_HELP => "Left click attacks. Right click centers. Hold Alt for the cursor.", "左クリックで攻撃、右クリックで正面、Alt長押しでカーソル表示", "左键攻击，右键回正，按住 Alt 显示光标。", "ЛКМ атакует, ПКМ центрирует. Удерживайте Alt для курсора.";
    CAMERA_PAD => "Move the right stick to look around. Use Back to center.", "右スティックで視点移動、戻るボタンで正面に戻します。", "右摇杆转动视角，按返回键回正。", "Обзор правым стиком. Нажмите Back для центрирования.";
    CAMERA_IV_DRAG => "Drag with the right button to turn horizontally.", "右ドラッグで左右に回転します。", "按住鼠标右键拖动来左右转动视角。", "Удерживайте ПКМ для поворота по горизонтали.";
    CAMERA_IVA_DRAG => "Drag with the left button to turn horizontally.", "左ドラッグで左右に回転します。", "按住鼠标左键拖动来左右转动视角。", "Удерживайте ЛКМ для поворота по горизонтали.";
    CAMERA_SPEED_HELP => "Adjust mouse turning speed in Free mode.", "フリーモードのマウス感度を調整します。", "调整自由视角下的鼠标灵敏度。", "Скорость поворота мышью в свободном режиме.";
    CAMERA_INVERT_HELP => "Reverse vertical mouse movement in Free mode.", "フリーモードでマウスの上下を反転します。", "在自由视角下反转鼠标的上下方向。", "Инверсия вертикали в свободном режиме.";
    CAMP => "Camp", "キャンプ", "营地", "Лагерь";
    CANCEL => "Cancel", "キャンセル", "取消", "Отмена";
    CANNOT_READ_BACKUPS => "Cannot read backups", "バックアップを読み込めません", "无法读取备份", "Ошибка чтения копий";
    CARD => "Card", "カード", "卡带", "Карточка";
    CASTER => "Caster", "使用者", "使用者", "Заклинатель";
    CATHEDRAL_OF_SHADOWS => "Cathedral of Shadows", "邪教の館", "邪教之馆", "Собор теней";
    CHALLENGE_QUESTS => "Challenge quests", "チャレンジクエスト", "挑战任务", "Доп. задания";
    CHANGE_SKILL_ORDER => "Change Skill Order", "スキルの並べ替え", "调整技能顺序", "Порядок навыков";
    CHANGE_BUTTONS => "Change buttons", "ボタン設定", "修改按键", "Сменить кнопки";
    CHANGE_KEYS => "Change keys", "キー設定", "修改按键", "Сменить клавиши";
    CHANGE_SKILLS => "Change skills", "スキル変更", "更换技能", "Сменить навыки";
    OVERWRITE_SLOT => "Overwrite slot", "上書き先", "覆盖存档", "Перезаписать";
    CHOOSE_A_SLOT_TO_SAVE_YOUR_PROGRESS => "Choose a slot to save your progress.", "セーブ先を選んでください。", "请选择存档位置。", "Выберите ячейку для сохранения.";
    CHOOSE_ANOTHER_GAME_FILE => "Choose another game file", "別のゲームファイルを選ぶ", "选择其他游戏文件", "Выбрать другую игру";
    CHOOSE_FILE => "Choose file", "ファイルを選ぶ", "选择文件", "Выбрать файл";
    CIRCLE => "Circle", "丸", "圆圈", "Круг";
    CLOSE => "Close", "閉じる", "关闭", "Закрыть";
    COMPENDIUM => "Compendium", "悪魔全書", "恶魔全书", "Компендиум";
    CLEAR_DATA => "Clear Data", "クリアデータ", "通关存档", "Итоги игры";
    CONFIRM => "Confirm", "決定", "确定", "Принять";
    CONTROLLER => "Controller", "コントローラー", "手柄", "Геймпад";
    COULD_NOT_BACK_UP_SAVES => "Could not back up saves", "バックアップに失敗しました", "存档备份失败", "Ошибка резервного копирования";
    COULD_NOT_LOAD_MODS => "Could not load mods", "MODを読み込めません", "无法加载模组", "Ошибка загрузки модов";
    COULD_NOT_WRITE_SETTINGS => "Could not write settings", "設定を保存できません", "无法保存设置", "Ошибка записи настроек";
    CREATE => "Create", "作成", "创建", "Создать";
    CROSS => "Cross", "バツ", "叉号", "Крест";
    CURRENT => "Current", "現在", "当前", "Текущее";
    DDS_AND_STREETPASS_REQUIRE_NINTENDO => "DDS and StreetPass require Nintendo 3DS services.", "DDSとすれちがい通信にはニンテンドー3DSのサービスが必要です。", "DDS 和擦肩通信需要 Nintendo 3DS 服务。", "DDS и StreetPass требуют служб Nintendo 3DS.";
    DARK => "Dark", "呪殺", "咒杀", "Тьма";
    DATABASE => "Database", "データベース", "数据库", "База данных";
    DEMON => "Demon", "悪魔", "恶魔", "Демон";
    DEMON_DATA => "Demon data", "悪魔情報", "恶魔资料", "Данные демона";
    DIFFICULTY => "Difficulty", "難易度", "难度", "Сложность";
    DISCARD_CHANGES => "Discard changes", "変更を破棄", "放弃更改", "Отменить изменения";
    DISMISS => "Dismiss", "別れる", "遣返", "Отпустить";
    DON_T_SPECIFY => "Don't specify", "指定なし", "不限", "Не указывать";
    DONE => "Done", "完了", "已完成", "Готово";
    DOWN => "Down", "下", "下", "Вниз";
    DX => "Dx", "技", "技", "Тч";
    EDIT_CARD => "Edit card", "カード編集", "编辑卡片", "Изменить карточку";
    EFFECTS => "Effects", "効果", "效果", "Эффекты";
    ELEC => "Elec", "電撃", "电击", "Электр.";
    EMPTY => "Empty", "空き", "空", "Пусто";
    END => "End", "終了", "结束", "Конец";
    ENTER => "Enter", "Enter", "回车", "Ввод";
    ENTER_CONFIRM => "Enter    Confirm", "Enter    決定", "回车    确定", "Enter    Принять";
    ENTER_SELECT_F1_RESUME => "Enter   Select        F1   Resume", "Enter   決定        F1   再開", "回车   选择        F1   继续", "Enter   Выбор        F1   Продолжить";
    ENTER_TOGGLE_PACKAGE_ESC_DISCARD => "Enter   Toggle package        Esc   Discard changes", "Enter   有効／無効        Esc   変更を破棄", "回车   启用或停用模组        Esc   放弃更改", "Enter   Переключить пакет        Esc   Отменить";
    ENTER_A_NAME => "Enter a name", "名前を入力", "输入姓名", "Введите имя";
    ENTRY => "Entry", "登録", "登记", "Запись";
    EQUIP => "Equip", "装備", "装备", "Надеть";
    EQUIPMENT => "Equipment", "装備", "装备", "Снаряжение";
    EXIT => "Exit", "終了", "退出", "Выход";
    EXTRA => "Extra", "サブ操作", "辅助操作", "Дополнительно";
    FFWD => "FFWD", "早送り", "快进", "Ускор.";
    FILE_PICKER_DISCONNECTED => "File picker disconnected", "ファイル選択が中断されました", "文件选择器已断开", "Нет связи с окном выбора";
    FIRE => "Fire", "火炎", "火炎", "Огонь";
    FIX_THE_PROFILE_ON_DISK_AND_RESTART => "Fix the profile on disk and restart.", "設定ファイルを修正し、再起動してください。", "请修复配置文件后重启。", "Исправьте профиль на диске и перезапустите игру.";
    FLEE => "Flee", "逃走", "逃跑", "Бежать";
    FLOOR_UP => "Floor +", "上の階", "上一层", "Этаж +";
    FLOOR_DOWN => "Floor −", "下の階", "下一层", "Этаж −";
    FORCE => "Force", "衝撃", "冲击", "Ветер";
    DISPLAY_PRESET => "Display preset", "表示プリセット", "画面预设", "Режим экрана";
    NATIVE_HD => "Native HD", "ネイティブ HD", "纯净高清", "Чёткий HD";
    HANDHELD_LCD => "Handheld LCD", "携帯機液晶", "掌机点阵", "Портативный ЖК";
    RETRO_CRT => "Retro CRT", "レトロ CRT", "复古彩监", "Ретро ЭЛТ";
    CUSTOM_FILTER => "Custom", "カスタム", "高级自定义", "Свой";
    FILTER_STYLE => "Filter", "フィルター", "滤镜", "Фильтр";
    LCD_STYLE => "LCD3x", "LCD3x", "LCD3x", "LCD3x";
    CRT_STYLE => "CRT-Hyllian", "CRT-Hyllian", "CRT-Hyllian", "CRT-Hyllian";
    UI_SCALE_HINT => "Left / Right   Adjust size     Resume to see changes", "左右でサイズ調整   ゲーム再開時に適用", "左右调节大小，返回游戏后生效", "Влево / Вправо   Размер     Продолжите игру для просмотра";
    UI_SCALE => "Single-screen UI size", "シングル画面のUIサイズ", "单屏 UI 大小", "Масштаб интерфейса";
    SHARPNESS => "Sharpness", "シャープネス", "锐化强度", "Резкость";
    FILTER_GAIN => "Brightness compensation", "明るさ補正", "亮度补偿", "Компенсация яркости";
    SCENE_LAYER => "Scene and background", "シーンと背景", "场景与背景", "Сцена и фон";
    ACTOR_LAYER => "Characters and demons", "キャラクターと悪魔", "角色与恶魔", "Герои и демоны";
    UI_LAYER => "UI and text", "UI と文字", "UI 与文字", "Интерфейс и текст";
    GAME_SPEED => "Fast-forward", "ゲームの早送り", "游戏加速", "Ускорение";
    MULTIPLIER => "Speed", "速度", "加速倍率", "Скорость";
    SPEED_HOLD => "Hold", "押している間", "按住", "Удержание";
    SPEED_TOGGLE => "Toggle", "押すたびに切替", "按一次切换", "Переключение";
    RIGHT_TRIGGER => "Right trigger (RT / R2)", "右トリガー (RT / R2)", "右扳机 (RT / R2)", "Правый курок (RT / R2)";
    SPEED_MODE => "Activation", "操作方法", "触发方式", "Активация";
    SPEED_HINT => "Left Shift activates fast-forward. Settings restore normal speed.", "左 Shift で早送り。設定を開くと通常の速度に戻ります", "左 Shift 可加速，打开设置会恢复正常速度", "Левый Shift ускоряет игру. В настройках скорость обычная.";
    TRIGGER_HINT => "Assign fast-forward to the right trigger in place of ZR.", "右トリガーを ZR から早送りに変更できます", "右扳机可从 ZR 改为加速", "Назначить ускорение на правый курок вместо ZR.";
    TRIGGER_OFF => "To enable fast-forward, change RT / R2 from ZR to Fast-forward.", "RT / R2 を ZR から早送りに変更すると使えます", "将右扳机 RT / R2 从 ZR 改为加速即可使用", "Смените действие RT / R2 с ZR на ускорение.";
    TRIGGER_HOLD => "Hold RT / R2 to fast-forward. Release to return to normal.", "RT / R2 を押している間だけ早送りします", "按住 RT / R2 加速，松开恢复正常速度", "Удерживайте RT / R2 для ускорения. Отпустите для отмены.";
    TRIGGER_TOGGLE => "Press RT / R2 to fast-forward. Press again to stop.", "RT / R2 を押すたびに早送りを切り替えます", "按下 RT / R2 加速，再按一次恢复正常速度", "Нажмите RT / R2 для ускорения. Повторите для отмены.";
    FRAME_INTERPOLATION => "Frame interpolation", "フレーム補間", "补帧", "Интерполяция кадров";
    FULLSCREEN => "Fullscreen", "フルスクリーン", "全屏", "Полный экран";
    FUNDRAISE => "Fundraise", "ファンド", "筹款", "Сбор денег";
    MACCA => "Macca", "マッカ", "魔币", "Макка";
    FUSE => "Fuse", "合体", "合体", "Объединить";
    FLYNN => "Flynn", "フリン", "弗林", "Флинн";
    FUSION => "Fusion", "合体", "合体", "Слияние";
    FUSION_ERROR => "Fusion Error", "合体事故", "合体事故", "Сбой слияния";
    FUSION_SEARCH => "Fusion search", "検索合体", "搜索合体", "Поиск слияния";
    FUSION_SKILLS => "Fusion skills", "合体スキル", "合体技能", "Навыки слияния";
    GAME_TEXT => "Game text", "ゲーム内テキスト", "游戏文本", "Текст игры";
    GO_BACK => "Go back", "戻る", "返回", "Назад";
    GOAL => "Goal", "目的地", "目的地", "Цель";
    GROUND => "Ground", "地上", "地面", "Земля";
    GUN => "Gun", "銃", "枪", "Огнестрел";
    HAVE => "Have", "所持", "持有", "Есть";
    HEADGEAR => "Headgear", "頭部", "头部", "Головной убор";
    HEALING => "Healing", "回復", "回复", "Лечение";
    HIDE_TEXT => "Hide text", "文字を隠す", "隐藏文字", "Скрыть текст";
    HOW_TO => "How to", "操作方法", "操作说明", "Справка";
    HUNTER_APPS => "Hunter Apps", "ハンターアプリ", "猎人应用", "Приложения";
    ITEM => "ITEM", "アイテム", "道具", "ПРЕДМЕТ";
    ICE => "Ice", "氷結", "冰冻", "Лёд";
    IMAGE => "Image", "画像", "图片", "Изображение";
    IMPORT_SMTIV_SAVE => "Import SMTIV Save", "前作データ引継ぎ", "继承前作存档", "Импорт SMT IV";
    INBOX => "Inbox", "受信箱", "收件箱", "Входящие";
    INFO => "Info", "詳細", "详情", "Сведения";
    INHERITING => "Inheriting", "継承中", "继承中", "Наследование";
    INTERNET => "Internet", "インターネット", "网络", "Интернет";
    ITEM_LABEL => "Item", "アイテム", "道具", "Предмет";
    ITEMS => "Items", "アイテム", "道具", "Предметы";
    ITS_SKILLS_ARE_UNKNOWN => "Its skills are unknown.", "スキルは不明です。", "技能未知。", "Навыки неизвестны.";
    JAPANESE_DONOR => "Japanese donor", "日本版ゲームファイル", "日版游戏文件", "Японская игра";
    KO => "KO", "戦闘不能", "无法战斗", "Нокаут";
    KEY_ITEMS => "Key items", "貴重品", "重要物品", "Ключевые предметы";
    KEYBOARD => "Keyboard", "キーボード", "键盘", "Клавиатура";
    LAW => "LAW", "ロウ", "秩序", "ПОРЯДОК";
    LANGUAGES => "Languages", "言語設定", "语言设置", "Языки";
    LAYER => "Layer", "階層", "楼层", "Слой";
    LEARNABLE => "Learnable", "習得可能", "可学习", "Доступно";
    LEFT => "Left", "左", "左", "Влево";
    LEFT_RIGHT => "Left / Right", "左右", "左右", "Влево / Вправо";
    LEFT_RIGHT_ADJUST_ENTER_MUTE => "Left / Right   Adjust       Enter   Mute", "左右   調整       Enter   ミュート", "左右   调节       回车   静音", "Влево / Вправо   Громкость       Enter   Без звука";
    LEFT_RIGHT_ADJUST_X_RESET => "Left / Right   Adjust       X   Reset", "左右   調整       X   初期化", "左右   调节       X   重置", "Влево / Вправо   Изменить       X   Сброс";
    LEGS => "Legs", "脚部", "腿部", "Ноги";
    LIGHT => "Light", "破魔", "破魔", "Свет";
    LOAD => "Load", "ロード", "读取", "Загрузить";
    LOAD_GAME => "Load Game", "ロード", "读取存档", "Загрузка";
    LOAD_A_PROFILE_TOML_WITH => "Install a mod in Easy Setup or load a profile.toml.", "Easy Setup で Mod を追加するか profile.toml を読み込んでください。", "请在 Easy Setup 中安装模组或加载 profile.toml。", "Установите мод в Easy Setup или загрузите profile.toml.";
    LOADING => "Loading…", "ロード中…", "读取中…", "Загрузка…";
    LU => "Lu", "運", "运", "Уд";
    MAX => "MAX", "最大", "最大", "МАКС";
    MA => "Ma", "魔", "魔", "Мг";
    MAIN => "Main", "メイン", "主要", "Основное";
    MAIN_QUESTS => "Main quests", "メインクエスト", "主线任务", "Сюжетные задания";
    MAP => "Map", "マップ", "地图", "Карта";
    MAPPER => "Mapper", "マッパー", "地图", "Навигатор";
    DESTINATION => "Destination", "移動先", "目的地", "Назначение";
    MAPPER_DESTINATION_UNKNOWN => "Mapper Destination Unknown", "目的地不明", "目的地未知", "Пункт назначения неизвестен";
    MASTER_VOLUME => "Master volume", "全体音量", "主音量", "Общая громкость";
    MENU => "Menu", "メニュー", "菜单", "Меню";
    MESSAGE => "Message", "メッセージ", "消息", "Сообщение";
    MIDO => "Mido", "ミドー", "米多", "Мидо";
    MOD_PROFILE => "Mod profile", "MOD構成", "模组配置", "Профиль модов";
    MOD_VERIFICATION_FAILED => "Mod verification failed", "MODの検証に失敗しました", "模组验证失败", "Ошибка проверки мода";
    TEXTURE_PACKS => "Texture Packs", "テクスチャパック", "贴图包", "Наборы текстур";
    PACK_CATEGORIES => "Texture Categories", "テクスチャの種類", "贴图分类", "Категории текстур";
    PACK_DEMONS => "Demon Artwork", "悪魔イラスト", "仲魔立绘", "Облики демонов";
    PACK_PORTRAITS => "Character Portraits", "キャラクター立ち絵", "角色立绘", "Портреты";
    PACK_BACKGROUNDS => "Backgrounds", "背景", "背景", "Фоны";
    PACK_MODELS => "3D Models", "3D モデル", "3D 模型", "3D-модели";
    PACK_FONTS => "Fonts", "フォント", "字体", "Шрифты";
    PACK_UI => "Interface", "インターフェース", "界面", "Интерфейс";
    PACK_OTHER => "Other Textures", "その他のテクスチャ", "其他贴图", "Прочие текстуры";
    PACK_DEFAULTS => "Restore Recommended Settings", "推奨設定に戻す", "恢复推荐设置", "Вернуть рекомендуемые настройки";
    PACK_INSTALL => "Install Texture Pack", "パックを追加", "安装贴图包", "Установить набор";
    PACK_REPLACE => "Update Texture Pack", "パックを更新", "更新贴图包", "Обновить набор";
    PACK_REMOVE => "Uninstall", "削除", "卸载", "Удалить";
    PACK_REMOVE_ASK => "Uninstall this pack?", "このパックを削除しますか？", "卸载此贴图包？", "Удалить этот набор?";
    PACK_REMOVE_RESTART => "Uninstall and restart", "削除して再起動", "卸载并重启", "Удалить и перезапустить";
    PACK_INSTALL_ASK => "Install texture pack?", "テクスチャパックを追加しますか？", "安装贴图包？", "Установить набор текстур?";
    PACK_HD_ENABLE => "Enable HD and restart", "HD を有効にして再起動", "启用高清贴图并重启", "Включить HD и перезапустить";
    PACK_HD_KEEP => "Keep HD off and restart", "HD をオフのまま再起動", "保持高清贴图关闭并重启", "Оставить HD выключенным и перезапустить";
    PACK_HD_OFF => "HD textures are off. Select Apply to review activation.", "HD は無効です。適用画面で有効にできます。", "高清贴图已关闭，可在应用时选择启用。", "HD-текстуры выключены. Примените изменения для включения.";
    PACK_SELECT => "Selected pack", "選択中のパック", "选中的贴图包", "Выбранный набор";
    PACK_CATEGORY_HINT => "Select a category to include or exclude it.", "項目を選んで有効・無効を切り替えます。", "选择分类可切换启用或停用。", "Выберите категорию для включения или отключения.";
    PACK_PROMPT => "Install and enable?", "追加して有効にしますか？", "安装并启用贴图包？", "Установить и включить?";
    PACK_UPDATE_ASK => "Replace this pack?", "このパックを更新しますか？", "更新此贴图包？", "Заменить набор?";
    PACK_ZIP => "Choose ZIP", "ZIP を選択", "选择 ZIP 压缩包", "Выбрать ZIP";
    PACK_FOLDER => "Choose Folder", "フォルダーを選択", "选择文件夹", "Выбрать папку";
    PACK_ACTIVE => "Enabled", "有効", "启用", "Включено";
    PACK_PREWARM => "Load on first draw", "初回描画時に読み込む", "首次显示前加载", "Загружать при показе";
    PACK_PROGRESS => "Reading textures", "読み込み中", "正在读取贴图", "Чтение текстур";
    PACK_ENTRIES => "Entries scanned", "確認した項目", "已检查项目", "Проверено записей";
    PACK_COUNT => "Selected", "選択中", "已选", "Выбрано";
    PACK_INDEXED => "Indexed", "登録済み", "已索引", "В индексе";
    PACK_LOADED => "Loaded", "読込済み", "已加载", "Загружено";
    PACK_PARTS => "Incomplete pack. Put all ZIPs in one folder and update.", "全ての ZIP を同じフォルダーに入れて更新してください。", "请将全部 ZIP 放在同一文件夹中，再更新贴图包。", "Набор неполный. Поместите все ZIP в одну папку и обновите.";
    PACK_PICK => "Select a ZIP or folder, or drop it on the window.", "ZIP かフォルダーを選択するか、画面にドロップしてください。", "选择 ZIP 或文件夹，也可直接拖入窗口。", "Выберите ZIP или папку либо перетащите их в окно.";
    PACK_HELP => "One pack can be active at a time.", "有効にできるパックは一つです。", "一次可启用一个贴图包。", "Активен только один набор.";
    PACK_PREWARM_HELP => "Wait for each new texture before showing it.", "最初の表示前に各テクスチャの読み込みを待ちます。", "首次显示时等待贴图加载完成，避免短暂显示原图。", "Ждать загрузки каждой новой текстуры перед показом.";
    PACK_ERROR => "Could not import textures", "読み込みに失敗しました", "贴图导入失败", "Ошибка импорта текстур";
    PACK_EXISTING => "Already installed", "インストール済み", "已安装", "Уже установлено";
    PACK_NO_FILES => "No compatible texture PNGs found", "対応する PNG がありません", "未找到兼容的 PNG 贴图", "Совместимые PNG не найдены";
    PACK_BAD_ID => "This pack is for a different game", "他のゲーム用のパックです", "贴图包的游戏 ID 不匹配", "Набор для другой игры";
    PACK_CHANGE => "Apply texture changes?", "変更を適用しますか？", "应用贴图更改？", "Применить текстуры?";
    PACK_PENDING => "Apply or discard your other changes first.", "他の変更を適用または破棄してください。", "请先应用或放弃其他更改。", "Сначала примените или отмените другие изменения.";
    MODS => "Mods", "MOD", "模组", "Моды";
    MOVE => "Move", "移動", "移动", "Движение";
    MOVE_BACK => "Move back", "後退", "后退", "Назад";
    MOVE_FORWARD => "Move forward", "前進", "前进", "Вперёд";
    MOVE_LEFT => "Move left", "左へ移動", "向左移动", "Влево";
    MOVE_RIGHT => "Move right", "右へ移動", "向右移动", "Вправо";
    MOVIES => "Movies", "ムービー", "过场动画", "Видео";
    MUTE => "Mute", "ミュート", "静音", "Без звука";
    MUTED => "Muted", "ミュート中", "已静音", "Звук выключен";
    NEUTRAL => "NEUTRAL", "ニュートラル", "中立", "НЕЙТРАЛИТЕТ";
    NEW => "NEW", "新着", "新增", "НОВОЕ";
    NEW_IMAGE => "NEW    Image", "新着    画像", "新增    图片", "НОВОЕ    Облик";
    NAME => "Name", "名前", "姓名", "Имя";
    NAMES => "Names", "名前", "姓名", "Имена";
    NEW_LABEL => "New", "新規", "新建", "Новый";
    NEW_GAME => "New Game", "ニューゲーム", "开始新游戏", "Новая игра";
    NEW_SKILL => "New skill", "新スキル", "新技能", "Новый навык";
    NEWER_BACKUPS => "Newer backups", "新しいバックアップ", "较新的备份", "Более свежие копии";
    NEXT => "Next", "次へ", "下一步", "Далее";
    NEXT_PAGE => "Next page", "次のページ", "下一页", "Следующая страница";
    NO_DATA => "No Data", "データなし", "无数据", "Нет данных";
    NO_PACKAGES => "No packages", "パッケージなし", "无模组", "Нет пакетов";
    NO_SAVES_AVAILABLE => "No saves available", "セーブデータがありません", "没有存档", "Сохранений нет";
    NO_SAVES_TO_BACK_UP_YET => "No saves to back up yet", "バックアップするデータがありません", "暂无可备份的存档", "Нечего копировать";
    NONE => "None", "なし", "无", "Нет";
    NOTE => "Note", "メモ", "笔记", "Заметка";
    NOTES => "Notes", "メモ", "笔记", "Заметки";
    OK => "OK", "決定", "确定", "ОК";
    OBTAINED => "Obtained", "入手", "获得", "Получено";
    OFF => "Off", "オフ", "关", "Выкл.";
    OLDER_BACKUPS => "Older backups", "古いバックアップ", "较早的备份", "Старые копии";
    ON => "On", "オン", "开", "Вкл.";
    OPTIONS => "Options", "オプション", "选项", "Параметры";
    ORDER => "Order", "並び順", "顺序", "Порядок";
    OTHER => "Other", "その他", "其他", "Прочее";
    PC_INTERFACE => "PC interface", "PC画面の言語", "PC 界面", "Интерфейс ПК";
    PC_SETTINGS => "PC settings", "PC設定", "PC 设置", "Настройки ПК";
    PACKAGES_FOR_NEXT_LAUNCH => "Packages for next launch", "次回起動時のパッケージ", "下次启动时启用的模组", "Пакеты на следующий запуск";
    PARENT_SKILLS => "Parent skills", "素材のスキル", "素材技能", "Навыки родителей";
    PARTNER => "Partner", "パートナー", "搭档", "Партнёр";
    PARTY => "Party", "パーティ", "队伍", "Отряд";
    LOST => "Lost", "行方不明", "失踪", "Потеряно";
    PENDING => "Pending", "適用待ち", "待应用", "Ожидает";
    PHYS => "Phys", "物理", "物理", "Физ.";
    PLAY_LOG => "Play Log", "プレイ記録", "游戏记录", "Журнал игры";
    PLEROMA => "Pleroma", "プレロマ", "强化", "Плерома";
    POSE => "Pose", "ポーズ", "姿势", "Поза";
    POSITION => "Position", "現在地", "定位", "Позиция";
    PRESS_A_KEY_OR_BUTTON_ESC_CANCELS => "Press a key or button. Esc cancels.", "キーまたはボタンを押してください。Escで取消。", "请按下键盘或手柄按键。按 Esc 取消。", "Нажмите кнопку или клавишу. Esc для отмены.";
    PREV => "Prev", "前へ", "上一步", "Назад";
    PREVIEW_UNAVAILABLE => "Preview unavailable", "プレビュー不可", "无法预览", "Просмотр недоступен";
    PREVIOUS_PAGE => "Previous page", "前のページ", "上一页", "Предыдущая страница";
    SALE_VALUE => "Value", "売値", "卖价", "Стоимость";
    PRICE => "Price", "価格", "价格", "Цена";
    PROFILE => "Profile", "プロフィール", "个人资料", "Профиль";
    PROFILE_CHANGED_ON_DISK_REOPEN => "Profile changed on disk. Reopen the game first.", "設定ファイルが変更されました。再起動してください。", "配置文件已更改，请重新启动游戏。", "Профиль изменён на диске. Перезапустите игру.";
    QUESTS => "Quests", "クエスト", "任务", "Задания";
    QUIT => "Quit", "終了", "退出", "Выйти";
    QUIT_GAME => "Quit game", "ゲームを終了", "退出游戏", "Выйти из игры";
    QUIT_GAME_PROMPT => "Quit game?", "ゲームを終了しますか？", "要退出游戏吗？", "Выйти из игры?";
    QUIT_WITHOUT_SAVING => "Quit without saving", "セーブせず終了", "不保存并退出", "Выйти без сохранения";
    RANKINGS => "Rankings", "ランキング", "排名", "Рейтинг";
    READING_SAVE_FILES => "Reading save files…", "セーブデータを確認中…", "正在检查存档…", "Чтение сохранений…";
    READING => "Reading…", "読み込み中…", "读取中…", "Чтение…";
    RECEIVED_CARDS => "Received cards", "受信カード", "收到的卡片", "Полученные карточки";
    RECOMMENDED => "Recommended", "おすすめ", "推荐", "Рекомендуется";
    RECOMMENDATIONS => "Recs.", "おすすめ", "推荐", "Советы";
    RECORDS => "Records", "記録", "记录", "Записи";
    REGISTER => "Register", "登録", "登记", "Записать";
    RELICS => "Relics", "遺物", "遗物", "Реликвии";
    REMAINING => "Remaining", "残り", "剩余", "Осталось";
    RESERVED_KEY => "Reserved key", "使用できないキーです", "此键已被系统占用", "Клавиша занята";
    RESET => "Reset", "リセット", "重置", "Сброс";
    RESET_BINDINGS => "Reset bindings", "割り当てを初期化", "重置按键", "Сбросить кнопки";
    RESOLUTION => "Resolution", "解像度", "分辨率", "Разрешение";
    RESTART_GAME => "Restart game", "ゲームを再起動", "重启游戏", "Перезапустить игру";
    RESTART_GAME_TO_APPLY => "Restart game to apply", "再起動して適用", "重启游戏后生效", "Перезапустите игру";
    RESTART_GAME_PROMPT => "Restart game?", "ゲームを再起動しますか？", "要重启游戏吗？", "Перезапустить игру?";
    RESTART_WITHOUT_SAVING => "Restart without saving", "セーブせず再起動", "不保存并重启", "Перезапустить без сохранения";
    RESTARTING_DISCARDS_UNSAVED_PROGRESS => "Restarting discards unsaved progress.", "再起動すると未保存の進行状況が失われます。", "重启会丢失尚未保存的进度。", "Несохранённый прогресс будет потерян.";
    RESTORE_AND_RESTART => "Restore and restart", "復元して再起動", "恢复并重启", "Восстановить и перезапустить";
    RESTORE_BACKUP_PROMPT => "Restore backup?", "バックアップを復元しますか？", "要恢复备份吗？", "Восстановить копию?";
    RESULTS => "Results", "戦闘結果", "战斗结果", "Результаты";
    FUSION_RESULTS => "Results", "検索結果", "检索结果", "Варианты";
    RESUME => "Resume", "再開", "继续游戏", "Продолжить";
    RESUME_TO_FINISH_FILE_ACCESS => "Resume to finish file access before quitting.", "再開してファイル操作の完了を待ってから終了してください。", "请先继续游戏，等待文件读写完成后再退出。", "Перед выходом продолжите игру до завершения записи.";
    RETRY_PROFILE => "Retry profile", "設定を再読み込み", "重新加载配置", "Повторить загрузку профиля";
    RETURN => "Return", "Enter", "回车", "Вернуться";
    REVIEW_PACKAGES => "Review packages", "パッケージを確認", "检查模组", "Проверить пакеты";
    RIGHT => "Right", "右", "右", "Вправо";
    RUN_SEARCH => "Run search", "検索開始", "开始搜索", "Начать поиск";
    SE_VOLUME => "SE Volume", "効果音", "音效音量", "Эффекты";
    SKILL => "SKILL", "スキル", "技能", "НАВЫК";
    SMT_IV_SAVE_BONUSES_REQUIRE => "SMT IV save bonuses require the original 3DS transfer.", "前作の引き継ぎ特典には3DS本体での転送が必要です。", "前作存档奖励需要通过原版 3DS 转移数据。", "Для бонусов SMT IV нужен перенос на 3DS.";
    STATUS => "STATUS", "ステータス", "状态", "СТАТУС";
    SAVE => "Save", "セーブ", "保存", "Сохранить";
    IMPORT_SAVES => "Import saves", "セーブデータを取り込む", "导入存档", "Импорт сохранений";
    PREVIEW_SAVES => "Preview saves", "セーブデータを確認", "预览存档", "Просмотр сохранений";
    NEXT_SOURCE => "Next profile", "次のユーザー", "下一个用户", "Другой профиль";
    CHOOSE_SAVE_FOLDER => "Choose emulator folder", "エミュレーターのフォルダーを選択", "选择模拟器目录", "Выбрать папку эмулятора";
    PICK_SDMC => "Choose sdmc or the USA game's save folder", "sdmc または北米版のセーブフォルダーを選択", "请选择 sdmc 或美版游戏的原始存档目录", "Выберите sdmc или папку сохранений USA";
    BAD_SOURCE => "No valid USA saves, or a file is damaged", "北米版のデータがないか、破損しています", "未找到有效美版存档，或文件已损坏", "Нет сохранений USA или файл повреждён";
    SOURCE_CHANGED => "Source changed. Preview again.", "データが変わりました。再度確認してください", "来源有变化，请重新预览", "Источник изменился. Повторите просмотр.";
    REPLACE_SAVES => "Replace all five slots?", "全5スロットを上書きしますか？", "要替换全部五个存档槽吗？", "Заменить все пять ячеек?";
    IMPORT_WARNING => "Local saves will be backed up. Unsaved progress will be lost.", "現在のセーブはバックアップされ、未保存の進行は失われます", "将自动备份本地存档，未保存的进度将丢失", "Будет создана копия. Несохранённый прогресс пропадёт.";
    IMPORT_AND_RESTART => "Import and restart", "取り込んで再起動", "导入并重启", "Импорт и перезапуск";
    SAVE_BACKUPS => "Save backups", "セーブデータのバックアップ", "存档备份", "Резервные копии";
    SAVED_FILES_BACKED_UP => "Saved files backed up", "バックアップしました", "已备份存档", "Копия создана";
    SAVES_MADE_WITH_MODS_MAY => "Saves made with mods may require the same packages.", "MOD使用時のセーブデータには同じ構成が必要な場合があります。", "使用模组时保存的存档可能需要相同的模组。", "Сохранения с модами могут требовать тех же пакетов.";
    SCOUT => "Scout", "スカウト", "招募", "Вербовка";
    SELECT => "Select", "選択", "选择", "Выбрать";
    SELECT_A_DATE_TO_RESTORE => "Select a date to restore all saved slots and extra data.", "全スロットと追加データを復元する日時を選んでください。", "选择备份日期以恢复所有存档及扩展数据。", "Выберите дату для восстановления всех ячеек и доп. данных.";
    SELECT_SKILL_TO_FORGET => "Select skill to forget", "忘れるスキルを選択", "选择要遗忘的技能", "Какой навык забыть?";
    SELL => "Sell", "売却", "出售", "Продать";
    SET_MAIN => "Set main", "メインに設定", "设为主要任务", "Сделать основным";
    SHARE => "Share", "共有", "分享", "Поделиться";
    SHOOT => "Shoot", "銃撃", "射击", "Стрелять";
    SKILL_LABEL => "Skill", "スキル", "技能", "Навык";
    SKILL_ORDER => "Skill order", "スキル順", "技能顺序", "Порядок навыков";
    SKILLS => "Skills", "スキル", "技能", "Навыки";
    SKIP => "Skip", "スキップ", "跳过", "Пропустить";
    SKIPPED => "Skipped", "無効", "已跳过", "Пропущено";
    SORT => "Sort", "並べ替え", "排序", "Сортировка";
    SOUND => "Sound", "サウンド", "声音", "Звук";
    SPACE => "Space", "スペース", "空格", "Пробел";
    SPECIAL => "Special", "特殊", "特殊", "Особое";
    SPECIAL_FUSION => "Special fusion", "特殊合体", "特殊合体", "Особое слияние";
    SPECIFY_ONE_INPUT_RECORDING => "Specify one input recording", "入力記録を一つ指定してください", "请选择一份输入记录", "Укажите одну запись ввода";
    SQUARE => "Square", "四角", "方框", "Квадрат";
    ST => "St", "力", "力", "Сл";
    START => "Start", "スタート", "开始", "Начать";
    START_WITHOUT_MODS => "Start without mods", "MODなしで起動", "禁用模组启动", "Без модов";
    STATUS_LABEL => "Status", "ステータス", "状态", "Статус";
    STATUS_AILMENT => "Status Ailment", "状態異常", "异常状态", "Состояние";
    STOCK => "Stock", "ストック", "后备", "Резерв";
    STREETPASS => "StreetPass", "すれちがい通信", "擦肩通信", "StreetPass";
    STREETPASS_SETTINGS => "StreetPass settings", "すれちがい通信設定", "擦肩通信设置", "Настройки StreetPass";
    STRENGTHEN => "Strengthen", "強化", "强化", "Усилить";
    SUMMON => "Summon", "召喚", "召唤", "Призвать";
    SWAP => "Swap", "入れ替え", "交换", "Поменять";
    SWITCH => "Switch", "切替", "切换", "Сменить";
    SYSTEM => "System", "システム", "系统", "Система";
    TALK => "TALK", "会話", "交谈", "РАЗГОВОР";
    TARGET => "TARGET", "対象", "目标", "ЦЕЛЬ";
    TALK_LABEL => "Talk", "会話", "交谈", "Говорить";
    TAP_RAPIDLY => "Tap rapidly", "連打", "连按", "Быстро нажимайте";
    THANKS => "Thanks", "お礼", "谢礼", "Спасибо";
    DLC_FORMAT => "Choose a USA DLC CIA, separate from the base game.", "北米版の追加コンテンツCIAを選んでください。", "请选择美版 DLC 的 CIA 文件，本体需单独选择。", "Выберите отдельный файл дополнений USA в формате CIA.";
    DLC_REGION => "This DLC is for another game or region. Use USA 0004008C0019A200.", "対象外のDLCです。北米版 0004008C0019A200 を選んでください。", "游戏或地区不符，请使用美版 0004008C0019A200。", "Другая игра или регион. Нужен USA 0004008C0019A200.";
    DLC_ENCRYPTED => "This DLC is encrypted. Choose a decrypted CIA.", "暗号化されています。復号済みのCIAを選んでください。", "DLC 仍有加密内容，请选择已解密的 CIA。", "Дополнение зашифровано. Выберите расшифрованный CIA.";
    DLC_MISSING => "Cannot open the DLC file. Choose it again.", "DLCファイルを開けません。選び直してください。", "无法打开 DLC 文件，请重新选择。", "Ошибка открытия дополнения. Выберите файл снова.";
    DLC_DAMAGED => "Damaged or unreadable DLC. Check the CIA file.", "追加コンテンツを読み込めません。CIAを確認してください。", "DLC 内容损坏或无法读取，请检查 CIA 文件。", "Ошибка чтения дополнения. Проверьте CIA.";
    DLC_EMPTY => "No add-ons in this CIA.", "追加コンテンツがありません。", "此 CIA 中没有可用的追加内容。", "В CIA нет дополнений.";
    DLC_RECOVER => "Starting without DLC. Use Add-On Content to choose the file again.", "DLCなしで起動します。追加コンテンツから選び直してください。", "将仅启动本体。请在标题菜单的追加内容中重新选择文件。", "Запуск без DLC. Выберите файл снова в разделе дополнений.";
    DLC_CHOOSE => "Choose CIA", "CIAを選択", "选择 CIA", "Выбрать CIA";
    DLC_REPLACE => "Change CIA", "CIAを変更", "更换 CIA", "Сменить CIA";
    DLC_REMOVE => "Disconnect", "解除", "断开关联", "Отключить";
    DLC_CLEAR => "Restart without DLC? Your CIA and saves will stay in place.", "DLCなしで再起動しますか？CIAとセーブデータは残ります。", "仅启动本体？原 CIA 和存档都会保留。", "Перезапустить без DLC? Файлы и сохранения останутся.";
    DLC_COUNT => "Add-ons detected by game", "認識された追加コンテンツ", "游戏已识别的追加内容", "Обнаружено дополнений";
    DLC_NONE => "No add-ons connected", "追加コンテンツ未設定", "尚未关联追加内容", "Дополнений нет";
    DLC_FILE => "Choose a decrypted USA DLC CIA for offline play. The 3DS shop is unavailable.", "北米版の復号済みDLC CIAを指定してください。ショップは利用できません。", "请选择已解密的美版 DLC CIA 供离线使用。3DS 商店不可用。", "Для игры без сети выберите расшифрованный DLC USA. Магазин 3DS закрыт.";
    DLC_HELP => "Check Challenge Quests and your Inbox as you progress.", "進行に応じてチャレンジクエストと受信箱を確認してください。", "随剧情推进，可在挑战任务和收件箱中查看追加内容。", "Проверяйте задания и входящие по ходу игры.";
    DLC_RESTART => "Selecting a file restarts the game. Keep the CIA in place.", "選択すると再起動します。CIAは移動しないでください。", "选择文件后游戏会重启。请保留 CIA 在原位置。", "Игра перезапустится. Оставьте CIA на месте.";
    DLC_SETUP => "Manage this file in RecompLauncher → Easy Setup.", "RecompLauncher の Easy Setup で変更できます。", "请在 RecompLauncher 的 Easy Setup 中管理文件。", "Управляйте файлом в RecompLauncher → Easy Setup.";
    DLC_SAFE => "Exit safe mode to change add-ons.", "変更するにはセーフモードを終了してください。", "请退出安全模式再更改追加内容。", "Выйдите из безопасного режима для изменения дополнений.";
    THERE_IS_NO_SAVED_GAME_IN_THIS_SLOT => "There is no saved game in this slot.", "このスロットにセーブデータはありません。", "该位置没有存档。", "В ячейке нет сохранения.";
    THIS_PORT_CANNOT_READ_A => "This port cannot read a second Game Card.", "この移植版では別のゲームカードを読み込めません。", "移植版无法读取另一张游戏卡。", "Вторая игровая карта не поддерживается.";
    THIS_SAVE_FILE_IS_UNAVAILABLE => "This save file is unavailable.", "このセーブデータは使用できません。", "此存档不可用。", "Сохранение недоступно.";
    THIS_SESSION => "This session", "今回のみ", "仅本次", "Этот сеанс";
    TITLE => "Title", "タイトル", "标题", "Заголовок";
    TOGGLE_PACKAGE => "Toggle package", "有効／無効", "切换模组", "Переключить пакет";
    TOKYO => "Tokyo", "東京", "东京", "Токио";
    TRADE => "Trade", "交換", "交易", "Обмен";
    TRIANGLE => "Triangle", "三角", "三角", "Треугольник";
    TUTORIALS => "Tutorials", "チュートリアル", "教程", "Обучение";
    UNAVAILABLE => "Unavailable", "利用不可", "不可用", "Недоступно";
    UNAVAILABLE_DURING_FILE_ACCESS_OR => "Unavailable during file access or replay", "ファイル操作中とリプレイ中は使用できません", "文件读写或回放期间不可用", "Недоступно при записи файлов или повторе";
    UNAVAILABLE_DURING_REPLAY => "Unavailable during replay", "リプレイ中は使用できません", "回放期间不可用", "Недоступно при повторе";
    UNKNOWN_DATE => "Unknown date", "日時不明", "日期未知", "Дата неизвестна";
    UNSAVED_PROGRESS_WILL_BE_LOST => "Unsaved progress will be lost.", "未保存の進行状況が失われます。", "尚未保存的进度将会丢失。", "Несохранённый прогресс будет потерян.";
    UNSAVED_PROGRESS_WILL_BE_LOST_LABEL => "Unsaved progress will be lost. Current files will be backed up.", "未保存の進行状況は失われます。現在のデータはバックアップされます。", "尚未保存的进度将会丢失。当前存档将自动备份。", "Прогресс без сохранения пропадёт. Текущие файлы будут скопированы.";
    UP => "Up", "上", "上", "Вверх";
    USE_SKILLS => "Use skills", "スキル使用", "使用技能", "Применить навыки";
    USER => "User", "使用者", "使用者", "Игрок";
    VIEW => "View", "表示", "查看", "Просмотр";
    VOICE => "Voice", "ボイス", "语音", "Голос";
    VOICE_VOLUME => "Voice Volume", "ボイス音量", "语音音量", "Громкость речи";
    WAIT_UNTIL_FILE_ACCESS_FINISHES => "Wait until file access finishes", "ファイル操作が終わるまでお待ちください", "请等待文件读写完成", "Дождитесь завершения работы с файлами";
    WEAKEN => "Weaken", "弱体", "弱化", "Ослабить";
    WEAPON => "Weapon", "武器", "武器", "Оружие";
    ZOOM => "Zoom", "ズーム", "缩放", "Масштаб";
    BRIEF => "Brief", "概要", "概要", "Сводка";
    AREA => "Area", "エリア", "区域", "Область";
    COMBINE => "Combine", "合体", "合体", "Объединить";
    POWER => "Power", "威力", "威力", "Сила";
    PWR => "Pwr", "威力", "威力", "Мощ.";
    CHOOSE_A_JAPANESE_DONOR_FILE_FIRST => "Choose Japanese FINAL in Easy Setup or Languages first", "Easy Setup または言語設定で日本版 FINAL を選択してください", "请先在 Easy Setup 或语言设置中选择日版 FINAL", "Выберите японскую FINAL в Easy Setup или в языках";
    EXPECTED_A_DECRYPTED_JAPANESE_BASE => "Expected a decrypted Japanese base game (CTR-P-BG4J)", "復号済みの日本版本編（CTR-P-BG4J）が必要です", "需要已解密的日版游戏本篇（CTR-P-BG4J）", "Нужна расшифрованная японская игра (CTR-P-BG4J)";
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_conflicts_keep_the_ids_and_action_independent_of_the_locale() {
        use crate::mods::Conflict;
        let clash = Conflict::Overlap("payout".into(), "sapphire".into(), "battle_reward".into());
        let dep = Conflict::dependency("addon", "core", &["addon".into(), "core".into()], true);
        let disabled = Conflict::dependency("addon", "core", &["addon".into()], true);
        let missing = Conflict::dependency("addon", "core", &["addon".into()], false);
        let locale_skip =
            Conflict::dependency("addon", "core", &["core".into(), "addon".into()], true);
        let invalid = Conflict::dependency("addon", "addon", &["addon".into()], true);
        assert!(disabled.notice().starts_with(MOD_ENABLE_DEP));
        assert!(missing.notice().starts_with(MOD_INSTALL_DEP));
        assert!(locale_skip.notice().starts_with(MOD_LOCALE_DEP));
        assert!(invalid.notice().starts_with(MOD_SELF_DEP));
        assert_eq!(
            clash.to_string(),
            "Conflicting edits to battle_reward by payout and sapphire"
        );
        assert_eq!(dep.to_string(), "addon requires core earlier in load order");
        for locale in ["en", "zh-Hans", "ja"] {
            let catalog = Catalog::new(locale, Default::default());
            assert!(catalog
                .get(&clash.notice())
                .ends_with("payout / sapphire  (battle_reward)"));
            assert!(catalog.get(&dep.notice()).ends_with("core > addon"));
            for err in [&clash, &dep, &disabled, &missing, &locale_skip, &invalid] {
                assert!(!catalog.get(&err.notice()).contains('\x1f'));
            }
        }
    }

    #[test]
    fn built_in_menus_have_glyphs_without_system_cjk_fonts() {
        use ab_glyph::{Font, FontRef};
        let font = FontRef::try_from_slice(include_bytes!("../vendor/menu-font.ttf")).unwrap();
        for m in MESSAGES {
            for ch in [m.en, m.ja, m.zh, m.ru]
                .into_iter()
                .flat_map(str::chars)
                .filter(|c| !c.is_ascii())
            {
                let glyph = font.glyph_id(ch);
                assert_ne!(glyph.0, 0, "{ch} in {} needs scripts/subset-font.py", m.en);
                if !ch.is_whitespace() {
                    assert!(font.outline(glyph).is_some(), "No outline for {ch}");
                }
            }
        }
    }
    #[test]
    fn results_use_the_screen_context_even_when_english_labels_match() {
        assert_eq!(binding("Results"), RESULTS);
        for (locale, battle, fusion) in [
            ("en", "Results", "Results"),
            ("ru-RU", "Результаты", "Варианты"),
            ("ja", "戦闘結果", "検索結果"),
            ("zh-Hans", "战斗结果", "检索结果"),
        ] {
            let catalog = Catalog::new(locale, Default::default());
            assert_eq!(catalog.get(RESULTS), battle);
            assert_eq!(
                catalog.get(&format!("{FUSION_RESULTS} 3")),
                format!("{fusion} 3")
            );
        }
        let overrides = Catalog::new(
            "ja",
            HashMap::from([
                ("Results".into(), "Legacy".into()),
                ("FUSION_RESULTS".into(), "Matches".into()),
            ]),
        );
        assert_eq!(overrides.get(RESULTS), "Legacy");
        assert_eq!(overrides.get(FUSION_RESULTS), "Matches");
    }

    #[test]
    fn locale_fallback_preserves_guest_names_and_old_overrides() {
        for (locale, value) in [
            ("zh-Hans", "返回"),
            ("zh", "返回"),
            ("ja-JP", "戻る"),
            ("de", "Back"),
        ] {
            let catalog = Catalog::new(locale, Default::default());
            assert_eq!(catalog.get(BACK), value);
            assert_eq!(catalog.get("Back"), "Back");
            assert_eq!(catalog.get(&format!("{BACK} 3")), format!("{value} 3"));
            assert_eq!(catalog.values.len(), MESSAGES.len());
            for m in MESSAGES {
                assert!(!m.en.is_empty() && !m.ja.is_empty() && !m.zh.is_empty());
            }
        }
        let old = Catalog::new(
            "ja",
            HashMap::from([("Load Game".into(), "Continue".into())]),
        );
        assert_eq!(old.get(LOAD_GAME), "Continue");
        assert!(!old.use_english_art(PARTNER));
        let en = Catalog::new("en-US", HashMap::from([("Partner".into(), "Ally".into())]));
        assert!(!en.use_english_art(PARTNER));
        assert!(en.use_english_art(EMPTY));
    }
}

pub fn language(code: &str) -> String {
    match code {
        "auto" => FOLLOW_VOICE,
        "en" => LANGUAGE_EN,
        "ja" => LANGUAGE_JA,
        "zh-Hans" => LANGUAGE_ZH_HANS,
        "ko" => LANGUAGE_KO,
        "fr" => LANGUAGE_FR,
        "de" => LANGUAGE_DE,
        "it" => LANGUAGE_IT,
        "ru" => LANGUAGE_RU,
        "es" => LANGUAGE_ES,
        _ => code,
    }
    .to_owned()
}

pub fn error_line(line: &str) -> String {
    if let Some((head, reason)) = line.split_once(": ") {
        format!("{}  {reason}", binding(head))
    } else {
        binding(line).to_owned()
    }
}

pub fn area(kind: u16, sub: u16) -> String {
    format!("{AREA} {kind:03} / {sub:02}")
}
pub fn compendium(percent: u32, title: &str) -> String {
    format!("{COMPENDIUM}    {percent}%   /   {title}")
}
pub fn skill(id: u16) -> String {
    format!("{SKILL} {id}")
}
pub fn power(amount: u16, quantity: u16) -> String {
    format!("{PWR} {amount}    ×{quantity}")
}
pub fn app_points(points: u32) -> String {
    format!("{HUNTER_APPS}    {points} AP")
}
pub fn fusion_search(level: u16) -> String {
    format!("{FUSION_SEARCH}    Lv. {level}")
}
