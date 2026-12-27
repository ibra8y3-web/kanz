/* Kanz site languages: Arabic (default), English, French.
   Additive client-side layer: it never changes the stored pages, it only shows them
   in the chosen language and remembers the choice. If anything fails it does nothing. */
(function () {
"use strict";
if (window.__kanzI18n) return; window.__kanzI18n = 1;
var DICT = {
"كنز | متجر تطبيقات أندرويد مفتوحة المصدر": [
"Kanz | Open-source Android app store",
"Kanz | Boutique d'applications Android open source"
],
"كنز: متجر تطبيقات أندرويد مفتوحة المصدر ومجانية فقط. خفيف على النت، بصمة SHA-256 لكل نسخة، وكل النسخ القديمة محفوظة.": [
"Kanz: an Android app store for free, open-source apps only. Light on data, a SHA-256 for every version, and every old version kept.",
"Kanz : une boutique d'applications Android pour les applications libres et open source uniquement. Légère en données, un SHA-256 par version, et toutes les anciennes versions conservées."
],
"كنز": [
"Kanz",
"Kanz"
],
"ما هو كنز": [
"What is Kanz",
"Qu'est-ce que Kanz"
],
"التثبيت": [
"Install",
"Installation"
],
"التطبيقات": [
"Apps",
"Applications"
],
"كنز، متجر التطبيقات المفتوحة": [
"Kanz, the open app store",
"Kanz, la boutique d'applications ouvertes"
],
"متجر أندرويد عربي لتطبيقات مفتوحة المصدر ومجانية فقط. خفيف على النت، وكل نسخة ليها بصمة SHA-256 تقدر تتأكد منها.": [
"An Android store for free, open-source apps only. Light on data, and every version has a SHA-256 you can check yourself.",
"Une boutique Android pour les applications libres et open source uniquement. Légère en données, et chaque version a un SHA-256 que vous pouvez vérifier."
],
"⬇ تحميل كنز": [
"⬇ Download Kanz",
"⬇ Télécharger Kanz"
],
"تصفّح التطبيقات": [
"Browse apps",
"Parcourir les applications"
],
"SHA-256 للملف:": [
"File SHA-256:",
"SHA-256 du fichier :"
],
"الإصدار: غير متاح": [
"Version: unavailable",
"Version : indisponible"
],
"app.json مش موجود": [
"app.json is missing",
"app.json est absent"
],
"ما هو كنز؟": [
"What is Kanz?",
"Qu'est-ce que Kanz ?"
],
"كنز تطبيق متجر لأندرويد بيجمع تطبيقات حرة ومفتوحة المصدر من مصادر موثوقة زي F-Droid وIzzyOnDroid، وبيضيف عليها تلقائيًا تطبيقات مفتوحة المصدر من مصادر إضافية بعد فحص آلي. مفيش تطبيقات مدفوعة ولا مكركة ولا معدّلة (mod).": [
"Kanz is an Android app store that gathers free, open-source apps from trusted sources such as F-Droid and IzzyOnDroid, and adds open-source apps from extra sources after an automated check. No paid, cracked or modified (mod) apps.",
"Kanz est une boutique d'applications Android qui rassemble des applications libres et open source de sources fiables comme F-Droid et IzzyOnDroid, et y ajoute des applications open source de sources supplémentaires après une vérification automatique. Aucune application payante, crackée ou modifiée (mod)."
],
"مفتوح المصدر فقط": [
"Open source only",
"Open source uniquement"
],
"ترخيص مفتوح معروف لكل تطبيق، وبدون كراك أو mod.": [
"A known open license for every app, with no cracks or mods.",
"Une licence libre connue pour chaque application, sans crack ni mod."
],
"بصمة لكل نسخة": [
"A fingerprint for every version",
"Une empreinte pour chaque version"
],
"بنعرض SHA-256 والتطبيق بيتأكد منها قبل التثبيت.": [
"We show the SHA-256 and the app verifies it before installing.",
"Nous affichons le SHA-256 et l'application le vérifie avant l'installation."
],
"كل النسخ القديمة": [
"Every old version",
"Toutes les anciennes versions"
],
"النسخ الجديدة بتتضاف وبس، ومفيش نسخة بتتمسح.": [
"New versions are only added; no version is ever removed.",
"Les nouvelles versions sont seulement ajoutées ; aucune n'est supprimée."
],
"خفيف على الداتا": [
"Light on data",
"Économe en données"
],
"التطبيق حجمه حوالي": [
"The app is about",
"L'application fait environ"
],
"، وبيعرض حجم أي تحميل قبل ما يبدأ. التحديثات الجزئية والأيقونات على الواي فاي.": [
", and it shows the size of any download before it starts. Icons and partial updates over Wi-Fi.",
", et il affiche la taille de chaque téléchargement avant de commencer. Icônes et mises à jour partielles en Wi-Fi."
],
"بيكبر لوحده": [
"It grows on its own",
"Il grandit tout seul"
],
"فاحص آلي كل 30 دقيقة بيدوّر على تطبيقات جديدة وإصدارات جديدة.": [
"An automated crawler runs every 30 minutes looking for new apps and new releases.",
"Un robot d'exploration passe toutes les 30 minutes chercher de nouvelles applications et de nouvelles versions."
],
"تنزيلاتي": [
"My downloads",
"Mes téléchargements"
],
"قايمة بكل اللي نزّلته أو ثبّته وحالته: جاري، محمّل، مثبّت.": [
"A list of everything you downloaded or installed, with its state: in progress, downloaded, installed.",
"La liste de tout ce que vous avez téléchargé ou installé, avec son état : en cours, téléchargé, installé."
],
"خطوات التثبيت": [
"Install steps",
"Étapes d'installation"
],
"اضغط زر": [
"Tap the",
"Appuyez sur le bouton"
],
"تحميل كنز": [
"Download Kanz",
"Télécharger Kanz"
],
"فوق (الملف حوالي": [
"button above (the file is about",
"ci-dessus (le fichier fait environ"
],
"افتح الملف من التنزيلات. لو أندرويد سأل، اسمح للمتصفح بتثبيت التطبيقات (مرة واحدة).": [
"Open the file from Downloads. If Android asks, allow your browser to install apps (once).",
"Ouvrez le fichier depuis Téléchargements. Si Android le demande, autorisez le navigateur à installer des applications (une fois)."
],
"اضغط": [
"Tap",
"Appuyez sur"
],
"تثبيت": [
"Install",
"Installer"
],
". لو عندك نسخة قديمة من كنز هتتحدّث فوقها وبياناتك بتفضل.": [
". If you have an older Kanz, it updates over it and your data stays.",
". Si vous avez une ancienne version de Kanz, elle se met à jour par-dessus et vos données restent."
],
"افتح كنز. أول مرة هيزامن التطبيقات، ولو أنت على بيانات الموبايل هيسألك قبل ما ينزّل.": [
"Open Kanz. The first time it syncs the apps, and on mobile data it asks before downloading.",
"Ouvrez Kanz. La première fois, il synchronise les applications, et en données mobiles il demande avant de télécharger."
],
"للتأكد إن الملف سليم: قارن SHA-256 المعروض فوق ببصمة الملف عندك (في أي تطبيق بيحسب الـ hash). لو مختلفة، متثبّتهوش.": [
"To be sure the file is intact: compare the SHA-256 above with your file's fingerprint (any app that computes hashes). If they differ, don't install it.",
"Pour vérifier que le fichier est intact : comparez le SHA-256 ci-dessus à l'empreinte de votre fichier (n'importe quelle application de hachage). Si elles diffèrent, ne l'installez pas."
],
"ده كتالوج كنز كامل: كل التطبيقات اللي بتظهر جوه تطبيق كنز (المصادر الإضافية المفحوصة آليًا + تطبيقات F-Droid المدمجة في التطبيق نفسه)، بنفس العدد. التطبيقات مش بتتنزّل غير لما تضغط الزرار.": [
"This is the full Kanz catalog: every app shown inside the Kanz app (the automatically checked extra sources + the F-Droid apps bundled in the app itself), with the same count. Nothing downloads until you press the button.",
"Voici le catalogue complet de Kanz : toutes les applications affichées dans l'application Kanz (les sources supplémentaires vérifiées automatiquement + les applications F-Droid intégrées à l'application elle-même), avec le même nombre. Rien ne se télécharge avant que vous appuyiez sur le bouton."
],
"تحميل التطبيقات": [
"Load apps",
"Charger les applications"
],
"ابحث بالاسم أو الوصف أو المطوّر…": [
"Search by name, description or developer…",
"Rechercher par nom, description ou développeur…"
],
"كنز مشروع مفتوح المصدر. الفحص الآلي مش بيضمن إن التطبيق آمن 100%، والتطبيقات من المصادر الإضافية غير مُراجَعة يدويًا.": [
"Kanz is an open-source project. Automated checks don't guarantee an app is 100% safe, and apps from extra sources are not manually reviewed.",
"Kanz est un projet open source. Les vérifications automatiques ne garantissent pas qu'une application est sûre à 100 %, et les applications des sources supplémentaires ne sont pas vérifiées à la main."
],
"جاري التحميل…": [
"Loading…",
"Chargement…"
],
"إعادة المحاولة": [
"Try again",
"Réessayer"
],
"المتصفح قديم ومش بيدعم فك الضغط. جرّب Chrome أو Safari حديث.": [
"This browser is too old to decompress. Try a recent Chrome or Safari.",
"Ce navigateur est trop ancien pour décompresser. Essayez un Chrome ou Safari récent."
],
"نسخ": [
"Copy",
"Copier"
],
"عرض الصفحة": [
"View page",
"Voir la page"
],
"مشاركة": [
"Share",
"Partager"
],
"🌐 المصدر": [
"🌐 Source",
"🌐 Source"
],
"(الأحدث)": [
"(latest)",
"(la plus récente)"
],
"⬇ تحميل": [
"⬇ Download",
"⬇ Télécharger"
],
"نسخ البصمة": [
"Copy fingerprint",
"Copier l'empreinte"
],
"تجريبية": [
"pre-release",
"pré-version"
],
"اتشالت من المصدر": [
"removed upstream",
"retirée en amont"
],
"اتعدّلت بعد النشر": [
"changed after release",
"modifiée après publication"
],
"بصمة من المصدر": [
"fingerprint from source",
"empreinte de la source"
],
"بصمة محسوبة": [
"computed fingerprint",
"empreinte calculée"
],
"غير مُراجَع يدويًا. مفحوص آليًا (ترخيص + بصمة) بس. ثبّت لو بتثق في المطوّر. الأفضل تثبّته من داخل تطبيق كنز عشان التحقق من البصمة.": [
"Not manually reviewed. Checked automatically (license + fingerprint) only. Install it if you trust the developer. Best installed from inside the Kanz app so the fingerprint is verified.",
"Non vérifiée à la main. Seulement contrôlée automatiquement (licence + empreinte). Installez-la si vous faites confiance au développeur. Le mieux : l'installer depuis l'application Kanz pour que l'empreinte soit vérifiée."
],
"اتنسخت ✓": [
"Copied ✓",
"Copié ✓"
],
"انسخ البصمة": [
"Copy the fingerprint",
"Copier l'empreinte"
],
"تم النسخ": [
"Copied",
"Copié"
],
"تم نسخ الرابط": [
"Link copied",
"Lien copié"
],
"أخرى": [
"Other",
"Autres"
],
"موسيقى وصوت": [
"Music & audio",
"Musique et audio"
],
"أمان وخصوصية": [
"Security & privacy",
"Sécurité et confidentialité"
],
"ذكاء اصطناعي": [
"Artificial intelligence",
"Intelligence artificielle"
],
"فيديو ومشاهدة": [
"Video & streaming",
"Vidéo et streaming"
],
"أدوات النظام": [
"System tools",
"Outils système"
],
"شبكات وواي فاي": [
"Network & Wi-Fi",
"Réseau et Wi-Fi"
],
"صور وتصميم": [
"Photos & design",
"Photos et design"
],
"كتب وقراءة": [
"Books & reading",
"Livres et lecture"
],
"مشغّلات وواجهات": [
"Launchers & UI",
"Lanceurs et interface"
],
"تقويم وتذكير": [
"Calendar & reminders",
"Calendrier et rappels"
],
"برمجة وأدوات مطورين": [
"Programming & dev tools",
"Programmation et outils dev"
],
"تعلم ولغات": [
"Learning & languages",
"Apprentissage et langues"
],
"تواصل ومراسلة": [
"Communication & messaging",
"Communication et messagerie"
],
"متصفحات": [
"Browsers",
"Navigateurs"
],
"ملاحظات وكتابة": [
"Notes & writing",
"Notes et écriture"
],
"مهام وإنتاجية": [
"Tasks & productivity",
"Tâches et productivité"
],
"ألعاب أخرى": [
"Other games",
"Autres jeux"
],
"كاميرا": [
"Camera",
"Appareil photo"
],
"صحة ولياقة": [
"Health & fitness",
"Santé et forme"
],
"ميزانية ومصروفات": [
"Budget & expenses",
"Budget et dépenses"
],
"بنوك ودفع": [
"Banking & payments",
"Banque et paiement"
],
"خرائط وملاحة": [
"Maps & navigation",
"Cartes et navigation"
],
"ملفات وإدارة": [
"Files & storage",
"Fichiers et stockage"
],
"شبكات اجتماعية": [
"Social networks",
"Réseaux sociaux"
],
"مزامنة ونسخ احتياطي": [
"Sync & backup",
"Synchronisation et sauvegarde"
],
"لوحات مفاتيح": [
"Keyboards",
"Claviers"
],
"متاجر وتسوق": [
"Stores & shopping",
"Boutiques et achats"
],
"تسجيل صوتي": [
"Voice recording",
"Enregistrement vocal"
],
"سيارة": [
"Car",
"Voiture"
],
"طقس": [
"Weather",
"Météo"
],
"نقل ومواصلات": [
"Transport",
"Transport"
],
"محاكيات ألعاب": [
"Game emulators",
"Émulateurs de jeux"
],
"تغذية وطبخ": [
"Food & cooking",
"Alimentation et cuisine"
],
"دين وعبادة": [
"Religion & worship",
"Religion et culte"
],
"راديو": [
"Radio",
"Radio"
],
"طبي وأدوية": [
"Medical & medicine",
"Médical et médicaments"
],
"أطفال وعائلة": [
"Kids & family",
"Enfants et famille"
],
"أخبار وRSS": [
"News & RSS",
"Actualités et RSS"
],
"ألعاب استراتيجية": [
"Strategy games",
"Jeux de stratégie"
],
"تأمل وصحة نفسية": [
"Meditation & mental health",
"Méditation et santé mentale"
],
"ألعاب الألغاز": [
"Puzzle games",
"Jeux de réflexion"
],
"سفر ورحلات": [
"Travel",
"Voyage"
],
"عملات رقمية": [
"Crypto",
"Crypto-monnaies"
],
"منزل وطاقة": [
"Home & energy",
"Maison et énergie"
],
"بودكاست": [
"Podcasts",
"Podcasts"
],
"قرآن وحديث": [
"Quran & hadith",
"Coran et hadith"
],
"ألعاب الأكشن": [
"Action games",
"Jeux d'action"
],
"تعارف وزواج": [
"Dating & marriage",
"Rencontres et mariage"
],
"حكومة وخدمات": [
"Government & services",
"Gouvernement et services"
],
"✓ الترخيص غير معلن": [
"ℹ License not declared",
"ℹ Licence non déclarée"
],
"ℹ الترخيص غير معلن": [
"ℹ License not declared",
"ℹ Licence non déclarée"
],
"متفحّص آليًا (ترخيص مفتوح + بصمة SHA-256) لكن مش مراجَع يدويًا.": [
"Checked automatically (open license + SHA-256), not manually reviewed.",
"Vérifiée automatiquement (licence libre + empreinte SHA-256), pas de relecture manuelle."
],
"الإصدار": [
"Version",
"Version"
],
"الحجم": [
"Size",
"Taille"
],
"الرخصة": [
"License",
"Licence"
],
"افتح في كنز": [
"Open in Kanz",
"Ouvrir dans Kanz"
],
"مشاركة الصفحة": [
"Share page",
"Partager la page"
],
"امسح الكود لفتح صفحة التطبيق": [
"Scan the code to open this app page",
"Scannez le code pour ouvrir la page de l'application"
],
"لو كنز مش متثبت عندك:": [
"Not installed yet:",
"Pas encore installé :"
],
"نزّل متجر كنز": [
"Get the Kanz store",
"Télécharger la boutique Kanz"
],
"المصدر | Source": [
"Source",
"Source"
],
"كل التطبيقات": [
"All apps",
"Toutes les applications"
],
"كل الحروف": [
"All letters",
"Toutes les lettres"
],
"قائمة تطبيقات": [
"App list",
"Liste d'applications"
],
"افتح القائمة في كنز": [
"Open the list in Kanz",
"Ouvrir la liste dans Kanz"
],
"القائمة فاضية.": [
"The list is empty.",
"La liste est vide."
],
"تعذر تحميل الأسماء.": [
"Couldn't load the names.",
"Impossible de charger les noms."
],
"واجهة المطورين (API مفتوحة)": [
"Developer API (open)",
"API développeurs (ouverte)"
],
"بيانات المتجر كلها متاحة كملفات JSON ثابتة، قراءة بس، من غير مفتاح ولا تسجيل. أي برنامج يقدر يسحبها ويدمجها. الملفات بتتحدّث مع كل تشغيل للمحرك (حوالي كل 30 دقيقة). مفيش حد رسمي للاستخدام، بس اطلب بحساب (cache) وما تعملش طلبات كتير ورا بعض: الاستضافة على GitHub Pages.": [
"All store data is published as static JSON, read-only, with no key and no sign-up. Any program can pull it and integrate it. Files refresh on every crawler run (about every 30 minutes). There is no official rate limit, but cache responses and don't fire many requests back to back: it is hosted on GitHub Pages.",
"Toutes les données de la boutique sont publiées en JSON statique, en lecture seule, sans clé ni inscription. N'importe quel programme peut les récupérer et les intégrer. Les fichiers sont actualisés à chaque passage du robot (environ toutes les 30 minutes). Il n'y a pas de limite officielle, mais mettez les réponses en cache et n'enchaînez pas les requêtes : l'hébergement est sur GitHub Pages."
],
"فهرس كل التطبيقات (@COUNT@) بحقول مختصرة.": [
"Index of all @COUNT@ apps with short fields.",
"Index des @COUNT@ applications avec des champs courts."
],
"سجل كامل لتطبيق، بكل النسخ المعروفة والبصمات.": [
"Full record for one app, with every known version and fingerprint.",
"Fiche complète d'une application, avec toutes les versions connues et leurs empreintes."
],
"وصف الحقول (JSON Schema).": [
"Field description (JSON Schema).",
"Description des champs (JSON Schema)."
],
"نسخة تطبيق كنز).": [
"the Kanz app version).",
"la version de l'application Kanz)."
],
"الروابط ثابتة (v1). لو الشكل اتغيّر بشكل يكسر التوافق هيبقى v2 ومعاه v1 شغّال لفترة. دعم CORS: GitHub Pages بيرجّع Access-Control-Allow-Origin: * للملفات الثابتة، فالمتصفح يقدر يقرأها مباشرة.": [
"URLs are stable (v1). A breaking change would ship as v2 with v1 kept alive for a while. CORS: GitHub Pages returns Access-Control-Allow-Origin: * for static files, so a browser can read them directly.",
"Les URL sont stables (v1). Un changement incompatible sortirait en v2, avec v1 maintenue un moment. CORS : GitHub Pages renvoie Access-Control-Allow-Origin: * pour les fichiers statiques, donc un navigateur peut les lire directement."
],
"الـslug = اسم التطبيق بحروف صغيرة وشرطات + أول 6 حروف من SHA-1 للمعرّف (موجود في كل سجل في الفهرس).": [
"The slug = the app name in lowercase with dashes + the first 6 characters of the SHA-1 of the id (present in every record in the index).",
"Le slug = le nom de l'application en minuscules avec des tirets + les 6 premiers caractères du SHA-1 de l'identifiant (présent dans chaque fiche de l'index)."
],
"الترخيص والبصمة: كل تطبيق عنده حقل license (معرّف SPDX أو null لو غير معلن) وsha256 للنسخ. التطبيقات من نوع live بتتفحص آليًا في كل تشغيل؛ baked من لقطة ثابتة وبياناتها قد تكون أقدم.": [
"License and fingerprint: every app has a license field (an SPDX id, or null if undeclared) and a sha256 for each version. live apps are checked automatically on every run; baked ones come from a static snapshot and their data may be older.",
"Licence et empreinte : chaque application a un champ license (un identifiant SPDX, ou null si non déclarée) et un sha256 par version. Les applications live sont vérifiées automatiquement à chaque passage ; les baked viennent d'un instantané statique et leurs données peuvent être plus anciennes."
],
"إضافة بيانات ودمجها": [
"Add data and integrate it",
"Ajouter des données et les intégrer"
],
"لإضافة تطبيق: افتح Issue بنموذج «إضافة تطبيق إلى كنز» في المستودع وحط الرابط — GitHub أو GitLab أو Codeberg أو صفحة التطبيق على F-Droid — والمحرك بيفحصه (ترخيص مفتوح + APK + SHA-256 + صلاحيات) ويرد على الـ Issue بالنتيجة. تطبيقات المطورين الموثوقين بتدخل تلقائيًا، وغيرهم بيستنى مراجعة صاحب المتجر. لإثبات ملكية المستودع: حط الكود اللي البوت بيديهولك في ملف KANZ-VERIFY.txt في جذر المستودع.": [
"To add an app: open an issue with the \"Submit an app to Kanz\" form in the repository and paste the link — GitHub, GitLab, Codeberg or the app's F-Droid page — and the crawler checks it (open license + APK + SHA-256 + permissions) and replies on the issue with the result. Apps from trusted developers are listed automatically; others wait for the store owner's review. To prove you own the repo: put the code the bot gives you in a KANZ-VERIFY.txt file at the repo root.",
"Pour ajouter une application : ouvrez une issue avec le formulaire « Proposer une application à Kanz » dans le dépôt et collez le lien — GitHub, GitLab, Codeberg ou la page F-Droid de l'application — et le robot la vérifie (licence libre + APK + SHA-256 + permissions) puis répond dans l'issue avec le résultat. Les applications de développeurs de confiance sont listées automatiquement ; les autres attendent la validation du propriétaire de la boutique. Pour prouver que le dépôt est le vôtre : placez le code donné par le bot dans un fichier KANZ-VERIFY.txt à la racine du dépôt."
],
"للدمج في نظامك: اسحب": [
"To integrate it into your system: pull",
"Pour l'intégrer à votre système : récupérez"
],
"دوريًا وقارن": [
"periodically and compare",
"périodiquement et comparez"
],
"ملفات data/ و docs/ في المستودع بتتولد من المحرك وأي تعديل يدوي عليها بيتكتب فوقه، فالمساهمة بتتم عن طريق نموذج الإضافة أو بفتح Issue/PR على كود المحرك (crawler/).": [
"The data/ and docs/ files in the repository are generated by the crawler and any manual edit is overwritten, so contribute through the submit form or by opening an issue/PR against the crawler code (crawler/).",
"Les fichiers data/ et docs/ du dépôt sont générés par le robot et toute modification manuelle est écrasée ; contribuez donc via le formulaire de proposition ou en ouvrant une issue/PR sur le code du robot (crawler/)."
],
"كنز | Kanz": [
"Kanz",
"Kanz"
],
"✓ ترخيص مفتوح (": [
"✓ Open license (",
"✓ Licence libre ("
],
") · بصمة SHA-256 · آخر إصدار:": [
") · SHA-256 fingerprint · latest release:",
") · empreinte SHA-256 · dernière version :"
],
") · آخر تحديث:": [
") · latest release:",
") · dernière version :"
],
"تحميل APK (": [
"Download APK (",
"Télécharger l'APK ("
],
"رمز ناير": [
"Nayr code",
"Code Nayr"
],
"امسح الرمز بكاميرا": [
"Scan the code with a camera",
"Scannez le code avec un appareil photo"
],
"تطبيق ناير": [
"Nayr app",
"Application Nayr"
],
"لقراءة رابط التطبيق.": [
"to read the app link.",
"pour lire le lien de l'application."
],
"الخصوصية": [
"Privacy",
"Confidentialité"
],
"سياسة الخصوصية | Privacy policy — كنز Kanz": [
"Privacy policy | Kanz",
"Politique de confidentialité | Kanz"
],
"كنز · Kanz": [
"Kanz",
"Kanz"
],
"بيانات المتجر كلها متاحة كملفات JSON ثابتة، قراءة بس،": [
"All store data is published as static JSON, read-only,",
"Toutes les données de la boutique sont publiées en JSON statique, en lecture seule,"
],
"من غير مفتاح ولا تسجيل": [
"with no key and no sign-up",
"sans clé ni inscription"
],
". أي برنامج يقدر يسحبها ويدمجها. الملفات بتتحدّث مع كل تشغيل للمحرك (حوالي كل 30 دقيقة). مفيش حد رسمي للاستخدام، بس اطلب بحساب (cache) وما تعملش طلبات كتير ورا بعض: الاستضافة على GitHub Pages.": [
". Any program can pull it and integrate it. Files refresh on every crawler run (about every 30 minutes). There is no official rate limit, but cache responses and don't fire many requests back to back: it is hosted on GitHub Pages.",
". N'importe quel programme peut les récupérer et les intégrer. Les fichiers sont actualisés à chaque passage du robot (environ toutes les 30 minutes). Il n'y a pas de limite officielle, mais mettez les réponses en cache et n'enchaînez pas les requêtes : l'hébergement est sur GitHub Pages."
],
"(نسخة تطبيق كنز).": [
"(the Kanz app version).",
"(la version de l'application Kanz)."
],
"وupdated. ملفات data/ و docs/ في المستودع بتتولد من المحرك وأي تعديل يدوي عليها بيتكتب فوقه، فالمساهمة بتتم عن طريق نموذج الإضافة أو بفتح Issue/PR على كود المحرك (crawler/).": [
"and updated. The data/ and docs/ files in the repository are generated by the crawler and any manual edit is overwritten, so contribute through the submit form or by opening an issue/PR against the crawler code (crawler/).",
"et updated. Les fichiers data/ et docs/ du dépôt sont générés par le robot et toute modification manuelle est écrasée ; contribuez donc via le formulaire de proposition ou en ouvrant une issue/PR sur le code du robot (crawler/)."
],
"وupdated.": [
"and updated.",
"et updated."
]
};
var RULES = [
  [new RegExp("^الإصدار: (.+)$"), "Version: $1", "Version : $1"],
  [new RegExp("^الحجم: (.+)$"), "Size: $1", "Taille : $1"],
  [new RegExp("^آخر تحديث: (.+?) • رقم الإصدار: (.+?) • ([\\d,]+) تطبيق \\((.+?) من المصادر الإضافية \\+ (.+?) مدمجة في التطبيق\\)$"), "Updated: $1 • Catalog rev: $2 • $3 apps ($4 from extra sources + $5 bundled in the app)", "Mis à jour : $1 • Révision du catalogue : $2 • $3 applications ($4 de sources supplémentaires + $5 intégrées à l'application)"],
  [new RegExp("^الكل \\((\\d+)\\)$"), "All ($1)", "Tout ($1)"],
  [new RegExp("^([\\d,]+) تطبيق \\(بيعرض أول (\\d+)\\)$"), "$1 apps (showing the first $2)", "$1 applications (affichage des $2 premières)"],
  [new RegExp("^([\\d,]+) تطبيق$"), "$1 apps", "$1 applications"],
  [new RegExp("^★ (.+?) • (.+?) • (\\d+) نسخة( • .+)?$"), "★ $1 • $2 • $3 versions$4", "★ $1 • $2 • $3 versions$4"],
  [new RegExp("^القسم: (.+) • أُضيف: (.+)$"), "Category: $1 • Added: $2", "Catégorie : $1 • Ajouté : $2"],
  [new RegExp("^ℹ فيه مشروع بنفس الاسم: (.+)$"), "ℹ There is a project with the same name: $1", "ℹ Un projet porte le même nom : $1"],
  [new RegExp("^(.+) \\(الأحدث\\)$"), "$1 (latest)", "$1 (la plus récente)"],
  [new RegExp("^تحميل (.+) APK \\((.+)\\) للأندرويد \\| كنز$"), "Download $1 APK ($2) for Android | Kanz", "Télécharger $1 APK ($2) pour Android | Kanz"],
  [new RegExp("^تحميل (.+) للأندرويد$"), "Download $1 for Android", "Télécharger $1 pour Android"],
  [new RegExp("^ - مجاني ومفتوح المصدر من متجر كنز$"), " - free and open source from the Kanz store", " - libre et open source, depuis la boutique Kanz"],
  [new RegExp("^، بترخيص (.+)$"), ", licensed $1", ", sous licence $1"],
  [new RegExp("^، آخر إصدار (.+)$"), ", latest release $1", ", dernière version $1"],
  [new RegExp("^✓ ترخيص مفتوح \\((.+?)\\)( · بصمة SHA-256)?( · (?:آخر إصدار|آخر تحديث): (.+))?$"), "✓ Open license ($1)$2$3", "✓ Licence libre ($1)$2$3"],
  [new RegExp("^تطبيقات تانية لنفس المطوّر \\((\\d+)\\)$"), "More apps from this developer ($1)", "Autres applications de ce développeur ($1)"],
  [new RegExp("^تطبيقات بحرف (.+) \\| كنز$"), "Apps starting with $1 | Kanz", "Applications commençant par $1 | Kanz"],
  [new RegExp("^تطبيقات (.+) \\| كنز$"), "$1 apps | Kanz", "Applications de $1 | Kanz"],
  [new RegExp("^كل التطبيقات \\((\\d+)\\)$"), "All apps ($1)", "Toutes les applications ($1)"],
  [new RegExp("^كل التطبيقات \\| كنز$"), "All apps | Kanz", "Toutes les applications | Kanz"],
  [new RegExp("^قائمة تطبيقات \\| كنز$"), "App list | Kanz", "Liste d'applications | Kanz"],
  [new RegExp("^واجهة المطورين \\| Kanz Developer API$"), "Developer API | Kanz", "API développeurs | Kanz"],
  [new RegExp("^تصفح ([\\d,]+) تطبيق أندرويد مفتوح المصدر ومجاني في متجر كنز - تحميل APK مباشر وبصمة SHA-256 لكل نسخة\\.$"), "Browse $1 free, open-source Android apps on the Kanz store - direct APK download and a SHA-256 for every version.", "Parcourez $1 applications Android libres et open source sur la boutique Kanz - téléchargement APK direct et un SHA-256 par version."],
  [new RegExp("^([\\d,]+) تطبيق أندرويد مفتوح المصدر يبدأ اسمه بحرف (.+) - تحميل APK مجاني ومباشر من متجر كنز\\.$"), "$1 free, open-source Android apps whose name starts with $2 - direct APK download from the Kanz store.", "$1 applications Android libres et open source dont le nom commence par $2 - téléchargement APK direct depuis la boutique Kanz."],
  [new RegExp("^تطبيقات أندرويد مفتوحة المصدر من (.+) على متجر كنز - تحميل APK مباشر ومجاني\\.$"), "Open-source Android apps from $1 on the Kanz store - free, direct APK download.", "Applications Android open source de $1 sur la boutique Kanz - téléchargement APK direct et gratuit."],
  [new RegExp("^فهرس كل التطبيقات \\((.+)\\) بحقول مختصرة\\.$"), "Index of all $1 apps with short fields.", "Index des $1 applications avec des champs courts."],
  [new RegExp("^⬇ ([\\d,]+) تحميل • 🟢 ([\\d,]+) متواجد الآن$"), "⬇ $1 downloads • 🟢 $2 online now", "⬇ $1 téléchargements • 🟢 $2 en ligne"],
  [new RegExp("^⬇ ([\\d,]+) تحميل$"), "⬇ $1 downloads", "⬇ $1 téléchargements"],
  [new RegExp("^🟢 ([\\d,]+) متواجد الآن$"), "🟢 $1 online now", "🟢 $1 en ligne"],
  [new RegExp("^\\(([\\d.]+ [KMG]B) • ([\\d,]+) تطبيق\\)$"), "($1 • $2 apps)", "($1 • $2 applications)"],
  [new RegExp("^التطبيقات لسه مش منشورة \\(HTTP (\\d+)\\)$"), "Apps are not published yet (HTTP $1)", "Les applications ne sont pas encore publiées (HTTP $1)"],
  [new RegExp("^NAYR-EMBLEM-(\\\\d+) · (\\\\d+) بايت$"), "NAYR-EMBLEM-$1 · $2 bytes", "NAYR-EMBLEM-$1 · $2 octets"],
  [new RegExp("^تطبيقات مجمّعة حسب صاحب المستودع أو اسم الحزمة \\(مش دايمًا نفس المطوّر بالظبط\\)\\.$"), "Apps grouped by repo owner or package name (not always the same developer).", "Applications regroupées par propriétaire du dépôt ou nom de paquet (pas toujours le même développeur)."],
];
var LS_KEY = "kanz_lang";
function getLang() {
  try { var v = localStorage.getItem(LS_KEY); if (v === "ar" || v === "en" || v === "fr") return v; } catch (e) {}
  return "ar";
}
var LANG = getLang();

/* set the direction before the first paint, so a returning visitor never sees the wrong way round */
try {
  var H = document.documentElement;
  H.setAttribute("data-kanz-lang", LANG);
  H.lang = LANG;
  H.dir = LANG === "ar" ? "rtl" : "ltr";
} catch (e) {}

function fill(tpl, m) {
  return tpl.replace(/\$(\d)/g, function (_, d) { var v = m[+d]; return v == null ? "" : v; });
}

var DKEYS = null;
function deepTranslate(s) {
  if (!s || !/[\u0600-\u06FF]/.test(s)) return s;
  if (!DKEYS) DKEYS = Object.keys(DICT).sort(function (a, b) { return b.length - a.length; });
  for (var i = 0; i < DKEYS.length; i++) {
    var k = DKEYS[i];
    if (s.indexOf(k) >= 0) s = s.split(k).join(LANG === "en" ? DICT[k][0] : DICT[k][1]);
  }
  return s;
}

function tr(s) {
  if (!s) return null;
  var d = DICT[s];
  if (d) return LANG === "en" ? d[0] : d[1];
  var cm = s.match(/^([\s\S]+) \((\d[\d,]*)\)$/);
  if (cm && DICT[cm[1]]) return (LANG === "en" ? DICT[cm[1]][0] : DICT[cm[1]][1]) + " (" + cm[2] + ")";
  var bm = s.match(/^✓ ترخيص مفتوح \((.+?)\)( · بصمة SHA-256)?( · (?:آخر إصدار|آخر تحديث): (.+))?$/);
  if (bm) {
    var out = LANG === "en" ? "✓ Open license (" + bm[1] + ")" : "✓ Licence libre (" + bm[1] + ")";
    if (bm[2]) out += LANG === "en" ? " · SHA-256 fingerprint" : " · empreinte SHA-256";
    if (bm[3]) out += (LANG === "en" ? " · latest release: " : " · dernière version : ") + bm[4];
    return out;
  }
  for (var i = 0; i < RULES.length; i++) {
    var m = s.match(RULES[i][0]);
    if (m) return deepTranslate(fill(LANG === "en" ? RULES[i][1] : RULES[i][2], m));
  }
  var mm = s.match(/^([\s\S]+) \| كنز$/);
  if (mm) { var p = tr(mm[1]); if (p) return p + " | Kanz"; }
  var pm = s.match(/^([:•·\-–—(]\s*)([\s\S]+)$/);
  if (pm) { var q = tr(pm[2]); if (q) return pm[1] + q; }
  return null;
}

/* exposed for inline scripts that build a string outside the DOM */
window.KANZ_T = function (s) { if (LANG === "ar") return s; var t = tr(s); return t == null ? s : t; };
window.KANZ_LANG = function () { return LANG; };

var OM = new WeakMap(), LW = new WeakMap(), OA = new WeakMap();
var TRM = new WeakMap();          /* text node -> machine translation for the current language */
var AR = /[\u0600-\u06FF]/;
var busy = false;

function doText(n) {
  var cur = n.nodeValue || "";
  var orig = OM.get(n), last = LW.get(n);
  if (orig === undefined || (last !== undefined && cur !== last)) { orig = cur; OM.set(n, orig); }
  if (!orig) return;
  var m = orig.match(/^(\s*)([\s\S]*?)(\s*)$/);
  var core = m[2];
  if (!core) return;
  var out = core;
  if (LANG !== "ar") {
    var t = tr(core);
    if (t != null) out = t;
    else if (TRM.has(n) && AR.test(core)) out = TRM.get(n);
  }
  var val = m[1] + out + m[3];
  if (val !== cur) n.nodeValue = val;
  LW.set(n, val);
}

var ATTRS = ["title", "placeholder", "aria-label", "alt"];
function doAttrs(el) {
  var store = OA.get(el);
  if (!store) { store = {}; OA.set(el, store); }
  for (var i = 0; i < ATTRS.length; i++) {
    var a = ATTRS[i], cur = el.getAttribute(a);
    if (cur == null || !cur) continue;
    if (store[a] === undefined || (store[a + "!"] !== undefined && cur !== store[a + "!"])) store[a] = cur;
    var orig = store[a], out = orig;
    if (LANG !== "ar") { var t = tr(orig.trim()); if (t != null) out = orig.replace(orig.trim(), t); }
    if (out !== cur) el.setAttribute(a, out);
    store[a + "!"] = out;
  }
}

function walkNode(el) {
  if (!el) return;
  if (el.nodeType === 3) { doText(el); return; }
  if (el.nodeType !== 1) return;
  var tag = el.tagName;
  if (tag === "SCRIPT" || tag === "STYLE" || tag === "CODE" || tag === "PRE" || tag === "NOSCRIPT" || tag === "TEXTAREA") return;
  if (el.hasAttribute && el.hasAttribute("data-noi18n")) return;
  doAttrs(el);
  for (var c = el.firstChild; c; c = c.nextSibling) walkNode(c);
}
function walk(root) {
  if (!root) return;
  if (root.nodeType === 3) { doText(root); return; }
  if (root.nodeType !== 1) return;
  walkNode(root);
}

function setMeta(name, val) {
  var m = document.querySelector('meta[name="' + name + '"]');
  if (m) m.setAttribute("content", val);
}
function setMetaProp(prop, val) {
  var m = document.querySelector('meta[property="' + prop + '"]');
  if (m) m.setAttribute("content", val);
}

var TITLE0 = null, DESC0 = null;
function applyMeta() {
  if (TITLE0 === null) {
    TITLE0 = document.title;
    var d = document.querySelector('meta[name="description"]');
    DESC0 = d ? (d.getAttribute("content") || "") : "";
  }
  var title = TITLE0, desc = DESC0;
  if (LANG !== "ar") {
    var t = tr(TITLE0); if (t != null) title = t;
    var dd = tr(DESC0); if (dd != null) desc = dd;
  }
  if (document.title !== title) document.title = title;
  if (desc) setMeta("description", desc);
  return title;
}

function appPage() { return /\/a\/[^\/]+\/?$/.test(location.pathname); }

function appMeta() {
  if (!appPage() || LANG === "ar") return;
  var h1 = document.querySelector("h1");
  if (!h1) return;
  var name = (h1.textContent || "").trim();
  var g = document.querySelectorAll(".g b bdi");
  var ver = g[0] ? (g[0].textContent || "").trim() : "";
  var size = g[1] ? (g[1].textContent || "").trim() : "";
  var t, d;
  if (LANG === "en") {
    t = "Download " + name + " APK" + (ver ? " (" + ver + ")" : "") + " for Android | Kanz";
    d = "Download " + name + (ver ? " " + ver : "") + " for Android" + (size ? " (" + size + ")" : "") + " - free and open source from the Kanz store.";
  } else {
    t = "Télécharger " + name + " APK" + (ver ? " (" + ver + ")" : "") + " pour Android | Kanz";
    d = "Télécharger " + name + (ver ? " " + ver : "") + " pour Android" + (size ? " (" + size + ")" : "") + " - libre et open source, depuis la boutique Kanz.";
  }
  document.title = t;
  setMeta("description", d);
  setMetaProp("og:title", t);
  setMetaProp("og:description", d);
}

var CSS = ".kanz-lang{display:inline-flex;align-items:center;gap:2px;margin-inline-start:auto;background:rgba(255,255,255,.2);border-radius:999px;padding:3px;vertical-align:middle;flex:none}" +
  ".kanz-lang button{border:0;background:transparent;color:#fff;font:600 12px/1 system-ui,-apple-system,'Segoe UI',Tahoma,sans-serif;padding:6px 9px;border-radius:999px;cursor:pointer;opacity:.92;font-family:inherit}" +
  ".kanz-lang button.on{background:#fff;color:#2e1f9e;opacity:1}" +
  "html[data-kanz-lang='en'] .top,html[data-kanz-lang='fr'] .top{display:flex;align-items:center;gap:10px;flex-wrap:wrap}" +
  "html[data-kanz-lang='en'] .b small,html[data-kanz-lang='fr'] .b small{display:none}" +
  "html[data-kanz-lang='en'] .n>span[dir='ltr'],html[data-kanz-lang='fr'] .n>span[dir='ltr'],html[data-kanz-lang='en'] .s>span[dir='ltr'],html[data-kanz-lang='fr'] .s>span[dir='ltr']{display:none}" +
  "html[data-kanz-lang='en'] .card.en,html[data-kanz-lang='fr'] .card.en{display:none}" +
  "html[data-kanz-lang='en'] #kanz-counter,html[data-kanz-lang='fr'] #kanz-counter{direction:ltr}" +
  "html[data-kanz-lang='en'] .pr-ar,html[data-kanz-lang='fr'] .pr-ar{display:none}" +
  "html[data-kanz-lang='ar'] .pr-fr,html[data-kanz-lang='en'] .pr-fr{display:none}" +
  "html[data-kanz-lang='fr'] .pr-en{display:none}";

function injectCss() {
  if (document.getElementById("kanz-i18n-css")) return;
  var s = document.createElement("style");
  s.id = "kanz-i18n-css";
  s.appendChild(document.createTextNode(CSS));
  (document.head || document.documentElement).appendChild(s);
}

function ui() {
  if (document.getElementById("kanz-lang")) return;
  var box = document.createElement("span");
  box.id = "kanz-lang";
  box.className = "kanz-lang";
  box.setAttribute("data-noi18n", "1");
  box.setAttribute("role", "group");
  box.setAttribute("aria-label", "Language / اللغة");
  var langs = [["ar", "عربي"], ["en", "EN"], ["fr", "FR"]];
  for (var i = 0; i < langs.length; i++) {
    (function (code, label) {
      var b = document.createElement("button");
      b.type = "button";
      b.setAttribute("data-l", code);
      b.textContent = label;
      b.onclick = function () { setLang(code); };
      box.appendChild(b);
    })(langs[i][0], langs[i][1]);
  }
  var host = document.querySelector("header.hero nav") || document.querySelector(".top") || document.body;
  var sp = host.querySelector ? host.querySelector(".sp") : null;
  if (sp && sp.parentNode === host) host.insertBefore(box, sp.nextSibling);
  else host.appendChild(box);
  mark();
}

function mark() {
  var box = document.getElementById("kanz-lang");
  if (!box) return;
  var bs = box.querySelectorAll("button");
  for (var i = 0; i < bs.length; i++) {
    var on = bs[i].getAttribute("data-l") === LANG;
    bs[i].className = on ? "on" : "";
    if (bs[i].getAttribute("data-l") === "ar") bs[i].textContent = LANG === "ar" ? "عربي" : "AR";
    bs[i].setAttribute("aria-pressed", on ? "true" : "false");
  }
}

function apply() {
  var h = document.documentElement;
  h.setAttribute("data-kanz-lang", LANG);
  h.lang = LANG === "ar" ? "ar" : LANG;
  h.dir = LANG === "ar" ? "rtl" : "ltr";
  busy = true;
  try {
    if (document.body) walk(document.body);
    applyMeta();
    appMeta();
  } finally { busy = false; }
  mark();
  sweepSoon();
}

function setLang(code) {
  if (code !== "ar" && code !== "en" && code !== "fr") return;
  LANG = code;
  TRM = new WeakMap();          /* translations belong to the language they were made for */
  trLoaded = false;
  try { localStorage.setItem(LS_KEY, code); } catch (e) {}
  apply();
  try { document.dispatchEvent(new CustomEvent("kanz:lang", {detail: code})); } catch (e) {}
}


/* ---------- catalog text (app descriptions, names, categories) ----------
   Anything still in Arabic after the built-in dictionary is sent to the counter Worker's
   /tr endpoint, which translates it once and keeps it in KV. The result is cached here in
   localStorage too, so a second visit shows it immediately. On any failure the original
   text stays: nothing is hidden and the page never breaks. */
var TR_BASE = window.KANZ_COUNTER_BASE || 'https://kanz-counter.ly5301679.workers.dev';
var trCache = {}, trLoaded = false, sweepTimer = null, sweeping = false;

function trLoad() {
  if (trLoaded) return;
  trLoaded = true;
  try { trCache = JSON.parse(localStorage.getItem("kanz_tr_" + LANG) || "{}") || {}; } catch (e) { trCache = {}; }
}
function trSave() {
  try { localStorage.setItem("kanz_tr_" + LANG, JSON.stringify(trCache)); } catch (e) {}
}
function applyHit(it, text) {
  TRM.set(it.n, text);
  var v = it.lead + text + it.trail;
  if (it.n.nodeValue !== v) it.n.nodeValue = v;
  LW.set(it.n, v);
}

function sweep() {
  if (LANG === "ar" || !document.body || sweeping) return;
  sweeping = true;
  try {
    trLoad();
    var nodes = [], seen = {}, queue = [], w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, null), n;
    while ((n = w.nextNode())) {
      var p = n.parentNode;
      if (!p || p.nodeType !== 1) continue;
      var tg = p.tagName;
      if (tg === "SCRIPT" || tg === "STYLE" || tg === "CODE" || tg === "PRE" || tg === "TEXTAREA") continue;
      if (p.closest && p.closest("[data-noi18n]")) continue;
      var cur = n.nodeValue || "";
      var m = cur.match(/^(\s*)([\s\S]*?)(\s*)$/);
      var core = m[2];
      if (!core || !AR.test(core)) continue;
      nodes.push({n: n, lead: m[1], trail: m[3], core: core});
      if (!seen[core]) { seen[core] = 1; if (core.length <= 1200) queue.push(core); }
    }
    for (var i = 0; i < nodes.length; i++) {
      var hit = trCache[nodes[i].core];
      if (hit) applyHit(nodes[i], hit);
    }
    if (!queue.length) return;
    var batch = queue.slice(0, 40);
    fetch(TR_BASE + "/tr", {method: "POST", headers: {"content-type": "application/json"}, body: JSON.stringify({l: LANG, s: batch})})
      .then(function (r) { return r.json(); })
      .then(function (j) {
        if (!j || !j.ok || !j.t) return;
        var got = false;
        for (var k = 0; k < batch.length; k++) {
          var t = j.t[k];
          if (t && t !== batch[k] && !AR.test(t)) { trCache[batch[k]] = t; got = true; }
        }
        if (!got) return;
        trSave();
        for (var i2 = 0; i2 < nodes.length; i2++) {
          var h = trCache[nodes[i2].core];
          if (h) applyHit(nodes[i2], h);
        }
      })
      .catch(function () {});
  } finally { sweeping = false; }
}

function sweepSoon() {
  if (LANG === "ar") return;
  clearTimeout(sweepTimer);
  sweepTimer = setTimeout(sweep, 350);
}

function boot() {
  injectCss();
  ui();
  apply();
  try {
    var mo = new MutationObserver(function (muts) {
      if (busy) return;
      busy = true;
      try {
        for (var i = 0; i < muts.length; i++) {
          var m = muts[i];
          if (m.type === "characterData") { doText(m.target); sweepSoon(); }
          else if (m.type === "childList") {
            for (var j = 0; j < m.addedNodes.length; j++) walk(m.addedNodes[j]);
          }
        }
      } finally { busy = false; }
    });
    mo.observe(document.body, {childList: true, subtree: true, characterData: true});
  } catch (e) {}
}

if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
else boot();
})();
