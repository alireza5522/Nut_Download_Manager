"use strict";
// Each page pairs help text with a screenshot from the isolated loopback test.
const chapters = [
  [
    "help",
    "overview",
    "Getting started",
    "شروع کار",
    "Use Add URL to download one file. Use Tasks for batches, imports and exports.|Select a category on the left to filter the list. Click a column heading to sort, then click twice more to restore queue order.|Double-click a file for connection details. Drag a heading to move its column. Right-click a row to change its queue.",
    "برای دریافت یک فایل، افزودن لینک را بزنید. دانلود گروهی، ورود و خروج فایل فهرست در منوی وظایف است.|با انتخاب یک دسته در سمت چپ، فهرست را فیلتر کنید. برای مرتب‌سازی روی عنوان ستون بزنید. کلیک دوم ترتیب را معکوس می‌کند و کلیک سوم ترتیب صف را برمی‌گرداند.|برای دیدن اتصال‌ها روی یک فایل دوبار کلیک کنید. برای جابه‌جایی ستون عنوان آن را بکشید. برای تغییر صف روی سطر راست‌کلیک کنید.",
  ],
  [
    "tutorial",
    "addEn",
    "Add a link",
    "افزودن یک لینک",
    "Press Ctrl+N and paste a direct HTTP or HTTPS file address. You can also paste a copied link with Ctrl+V in the main window.|For a protected HTTPS file, select Use authorization and enter the site login. Basic login only works with a direct URL.|Press OK to check the file name and size. Some servers do not report the size in advance.",
    "کلیدهای Ctrl+N را بزنید و لینک مستقیم HTTP یا HTTPS را در کادر نشانی بچسبانید. روی پنجرهٔ اصلی هم می‌توانید Ctrl+V را بزنید.|اگر فایل HTTPS احراز هویت Basic می‌خواهد، گزینهٔ احراز هویت را فعال و نام کاربری و رمز را وارد کنید. برای این حالت لینک مستقیم و بدون تغییر مسیر لازم است.|با تأیید، نام و حجم فایل بررسی می‌شود. بعضی سرورها حجم را پیش از شروع اعلام نمی‌کنند.",
  ],
  [
    "save",
    "file",
    "Save a file",
    "ذخیرهٔ فایل",
    "Review the proposed file name. Choose a category or use the plus button to create one.|Use the browse button to choose the destination. Remember this path saves that folder for the selected category.|Select Start Download to begin or Download Later to wait for the queue. An existing file gets a numbered alternative name.",
    "نام پیشنهادی را بررسی کنید. دسته‌ای را انتخاب کنید یا با دکمهٔ + دسته بسازید.|برای تعیین مسیر و نام فایل روی دکمهٔ سه‌نقطه بزنید. گزینهٔ یادآوری مسیر، پوشه را برای دستهٔ انتخابی نگه می‌دارد.|شروع دانلود را برای دریافت فوری و دانلود بعداً را برای انتظار در صف بزنید. اگر فایل هم‌نامی وجود داشته باشد، به نام فایل جدید شماره اضافه می‌شود.",
  ],
  [
    "transfer",
    "progress",
    "Pause and resume",
    "توقف و ادامه",
    "Double-click the active row and expand Details to see how much each connection has received.|Use Stop to pause a file. Select it and press Resume to continue.|The server must support byte ranges and a stable file identifier. If the file changed or the server cannot resume, the download starts over.",
    "روی دانلود فعال دوبار کلیک کنید و جزئیات را باز کنید تا حجم دریافتی هر اتصال را ببینید.|برای مکث، توقف را بزنید. برای ادامه، سطر را انتخاب کنید و ادامه را بزنید.|سرور باید از دریافت بازهٔ بایت و شناسهٔ پایدار پشتیبانی کند. اگر نسخهٔ فایل تغییر کند یا ادامه ممکن نباشد، دریافت از ابتدا شروع می‌شود.",
  ],
  [
    "categories",
    "categories",
    "Categories and queues",
    "دسته‌ها و صف‌ها",
    "Expand All Downloads, Unfinished or Finished with the arrow beside the folder. Select a file type to narrow the results.|Use the arrow keys to navigate. Drag the divider to adjust the width. Restore a hidden panel from View.|Expand Queues to inspect a queue. Use the context menu on selected files to move them to another queue.",
    "با فلش کنار پوشه، همهٔ دانلودها، ناتمام یا تکمیل‌شده را باز کنید و روی نوع فایل بزنید.|با کلیدهای جهت بین شاخه‌ها حرکت کنید. برای تغییر عرض، مرز ستون را بکشید. پنل مخفی را از منوی نمایش برگردانید.|برای دیدن محتوای صف، شاخهٔ صف‌ها را باز کنید. برای تغییر صف، فایل‌ها را انتخاب کنید و از منوی راست‌کلیک جابه‌جایی به صف را بزنید.",
  ],
  [
    "pattern",
    "pattern",
    "Numbered links",
    "لینک‌های شماره‌دار",
    "Choose Tasks and Add batch download. Replace the changing part of the address with an asterisk.|For episode01.zip through episode10.zip use episode*.zip, numbers 1 to 10 and a width of 2. Choose Letters for an alphabetic sequence.|Review the first, second and last links. Press OK to verify the generated list.",
    "در وظایف، افزودن دانلود گروهی را بزنید و قسمت متغیر لینک را با ستاره عوض کنید.|برای دریافت episode01.zip تا episode10.zip، الگوی episode*.zip را وارد کنید. بازه را ۱ تا ۱۰ و تعداد رقم را ۲ بگذارید. برای توالی الفبایی، حروف را انتخاب کنید.|اولین، دومین و آخرین لینک را بررسی کنید و تأیید بزنید تا جدول بررسی باز شود.",
  ],
  [
    "batch",
    "batch",
    "Batch and clipboard",
    "گروهی و کلیپ‌بورد",
    "Copy one direct link per line. Choose Add batch download from clipboard in Tasks.|Check the files to keep. Choose a single destination or separate folders by category. Preview requests contact the server before confirmation.|OK saves the selection without starting it. Use Start Queue when ready.",
    "هر لینک مستقیم را در خط جداگانه کپی کنید و در وظایف، دانلود گروهی از کلیپ‌بورد را بزنید.|موارد دلخواه را تیک بزنید و پوشهٔ مشترک یا ذخیره بر اساس دسته را انتخاب کنید. هنگام بررسی، پیش از تأیید هم برای دریافت مشخصات به سرور درخواست فرستاده می‌شود.|تأیید، فایل‌ها را بدون شروع خودکار ثبت می‌کند. هر زمان آماده بودید، شروع صف را بزنید.",
  ],
  [
    "categoriesEdit",
    "editCat",
    "Category rules",
    "قوانین دسته‌ها",
    "Click a category once to filter the list. Double-click to edit it. Use + in Download File Info to create one.|Enter extensions separated by spaces. Limit matches to sites such as *.example.org if needed.|Browse to the destination and choose whether to remember later changes.",
    "یک بار روی دسته بزنید تا فهرست فیلتر شود. برای ویرایش دوبار کلیک کنید. از دکمهٔ + در مشخصات دانلود برای ساخت دسته استفاده کنید.|پسوندها را با فاصله بنویسید. در صورت نیاز با الگویی مانند ‎*.example.org‎ سایت‌ها را محدود کنید.|پوشهٔ مقصد را تعیین کنید و در صورت نیاز به‌خاطر سپردن آخرین مسیر را فعال کنید.",
  ],
  [
    "fileDetails",
    "properties",
    "File properties",
    "مشخصات فایل",
    "Right-click a row and choose Properties. Use Ctrl+M to focus the path.|Stop the transfer before editing its location or URL. Changing the URL restarts incomplete transfers.|Credentials stay in memory for this session.",
    "روی سطر راست‌کلیک کنید و مشخصات را بزنید. با Ctrl+M مستقیماً مسیر را ویرایش کنید.|برای تغییر مسیر یا لینک ابتدا دانلود را متوقف کنید. تغییر لینک، دانلود نیمه‌کاره را از ابتدا آغاز می‌کند.|اطلاعات ورود تنها در حافظه و تا پایان این اجرا می‌ماند.",
  ],
  [
    "progressTabs",
    "fileSpeed",
    "Download tabs and tray",
    "زبانه‌ها و کنار ساعت",
    "Use Speed Limiter for the current file. Check Remember to keep its cap after a pause.|Hide tab removes the tab. Restore it in Options → Downloads.|Use the green arrow to hide a window. Right-click the green tray icon to restore one window or all windows.",
    "سقف سرعت این فایل را انتخاب کنید. برای حفظ آن بعد از توقف، گزینهٔ به‌خاطر سپردن را فعال کنید.|با پنهان کردن زبانه آن را ببندید و از تنظیمات، بخش دانلودها، برگردانید.|فلش سبز پنجره را کنار ساعت می‌برد. روی آیکن سبز راست‌کلیک کنید تا یک یا همهٔ پنجره‌ها را باز کنید.",
  ],
  [
    "queueUsage",
    "quota",
    "Download limits",
    "سقف حجم دانلود",
    "In Scheduler choose Download limits and enable the checkbox.|Set a shared allowance in MB and an interval in hours. Apply saves it.|A warning appears at 90% if enabled. Transfers wait for the next interval once the limit is reached.",
    "در زمان‌بندی، محدودیت‌های دانلود را باز و فعال کنید.|حجم مشترک بر حسب مگابایت و بازه بر حسب ساعت را وارد کنید و اعمال را بزنید.|اگر هشدار فعال باشد در ۹۰ درصد مصرف پیام می‌گیرید. با پر شدن سقف، دریافت تا بازهٔ بعد منتظر می‌ماند.",
  ],
  [
    "helpGrab",
    "batch",
    "Grabber Help",
    "جمع‌آوری لینک از صفحه",
    "The desktop site grabber is unavailable in this version. Use the browser extension to collect links from an open page.|Select the links and right-click Download selected links with Nut.|Review the list in the batch window, check the files you want and start the queue.",
    "دریافت مستقیم لینک‌های یک صفحه از داخل برنامه در این نسخه فعال نیست. از افزونهٔ مرورگر استفاده کنید.|لینک‌های صفحه را انتخاب کنید و از منوی راست‌کلیک گزینهٔ Download selected links with Nut را بزنید.|در پنجرهٔ گروهی فایل‌های دلخواه را تیک بزنید و پس از تأیید، صف را شروع کنید.",
  ],
  [
    "helpQ",
    "scheduleEn",
    "Scheduler and queues",
    "صف و زمان‌بندی",
    "Open Scheduler and select a queue. Use New queue to separate a group of files.|Set the start time and choose a date or weekdays. A stop time earlier than the start time ends the run the next day.|Select Apply and keep the computer awake with Nut running. Stop Queue pauses that queue only. The synchronization queue checks server validators on each run and saves changed versions separately.",
    "زمان‌بندی را باز کنید و صف را انتخاب کنید. برای جدا کردن یک گروه از فایل‌ها، صف جدید بسازید.|ساعت شروع را فعال کنید و تاریخ یا روزهای هفته را انتخاب کنید. اگر ساعت پایان از ساعت شروع زودتر باشد، دانلود روز بعد متوقف می‌شود.|اعمال را بزنید. رایانه باید بیدار و Nut در حال اجرا باشد. توقف صف فقط همان صف را متوقف می‌کند. صف همگام‌سازی در هر اجرا شناسهٔ نسخهٔ سرور را بررسی و نسخهٔ تغییرکرده را جداگانه ذخیره می‌کند.",
  ],
  [
    "limit",
    "limiter",
    "Speed Limiter",
    "محدودیت سرعت",
    "Open Speed Limiter settings in Downloads. Enter the maximum speed for one file in kilobytes per second.|Confirm the value and choose Turn on. The startup checkbox applies on the next launch.|The total limit in Options is shared across files. Turn off disables the menu limit only.",
    "در دانلودها، تنظیمات محدودیت سرعت را باز کنید و سقف سرعت هر فایل را بر حسب کیلوبایت بر ثانیه وارد کنید.|عدد را تأیید کنید و گزینهٔ روشن را بزنید. تیک روشن‌شدن هنگام اجرا برای بار بعد است.|سقف کل در تنظیمات بین فایل‌ها مشترک است. گزینهٔ خاموش فقط محدودیت همین منو را برمی‌دارد.",
  ],
  [
    "connections",
    "connection",
    "Connections",
    "اتصال‌های هم‌زمان",
    "Open Options and select Connection. Use More settings to set the number of simultaneous files.|Set the maximum number of connections per file. Small files may use fewer connections.|If a server repeatedly refuses connections, lower the number of connections. A partial download keeps its original parts.",
    "در تنظیمات، زبانهٔ اتصال را باز کنید. در تنظیمات بیشتر تعداد فایل‌های هم‌زمان را انتخاب کنید.|حداکثر اتصال برای هر فایل را تنظیم کنید. فایل کوچک ممکن است اتصال‌های کمتری به کار بگیرد.|اگر سرور مکرر اتصال را رد می‌کند، تعداد اتصال را کم کنید. فایل نیمه‌کاره بخش‌بندی قبلی خود را حفظ می‌کند.",
  ],
  [
    "proxy",
    "proxy",
    "Proxy and browser settings",
    "پراکسی و مرورگر",
    "Open Options, then Proxy / Socks. Choose the Windows settings or a manual proxy type.|For a fixed proxy, enter the host and port separated by a colon. For automatic configuration, enter the PAC address.|Save the settings. Start or resume a file to use the new route. A separate browser proxy can be sent with a link from the extension.",
    "در تنظیمات، پراکسی / ساکس را باز کنید و مسیر ویندوز یا نوع پراکسی دستی را انتخاب کنید.|برای پراکسی ثابت، نشانی و پورت را مانند 127.0.0.1:8080 وارد کنید. برای پیکربندی خودکار، نشانی PAC را بدهید.|تنظیمات را ذخیره کنید و دانلود را شروع کنید یا ادامه دهید. اگر مرورگر پراکسی جداگانه دارد، لینک را با افزونه بفرستید.",
  ],
  [
    "browser",
    "options",
    "Browser integration",
    "اتصال مرورگر",
    "Keep the extracted program in a permanent folder. Enable the browser in General options.|Open the extensions page in Chrome or Edge. Enable developer mode, load the unpacked extension and copy its ID.|Follow the local setup instructions below to connect the extension. Click the extension icon to load the settings and enable panels on the current page.",
    "پوشهٔ استخراج‌شدهٔ برنامه را در یک مسیر ثابت بگذارید. در تنظیمات عمومی، مرورگر را فعال کنید.|در صفحهٔ افزونه‌های Chrome یا Edge حالت توسعه‌دهنده را روشن کنید، پوشهٔ browser\\extension را با Load unpacked انتخاب و شناسهٔ افزونه را کپی کنید.|از راهنمای نصب محلی زیر برای ثبت اتصال استفاده کنید. روی آیکن افزونه بزنید تا تنظیمات و پنل‌ها در همان صفحه فعال شوند.",
  ],
  [
    "browserPanels",
    "optPanels",
    "Browser panels",
    "پنل‌های مرورگر",
    "Choose the full or mini button for direct media links. Use the second tab for links in selected text.|Click the extension on an open page to apply changes. Protected players and blob streams have no direct file link.",
    "دکمهٔ کامل یا کوچک را برای لینک مستقیم رسانه انتخاب کنید. زبانهٔ دوم مربوط به لینک‌های داخل متن انتخابی است.|برای اعمال تنظیمات روی افزونه در صفحهٔ باز کلیک کنید. رسانه‌های محافظت‌شده و پخش جریانی blob لینک فایل مستقیم ندارند.",
  ],
  [
    "fileTypes",
    "types",
    "File types",
    "نوع فایل‌ها",
    "Separate extensions and excluded sites with spaces. Use * for a wildcard.|Edit list adds exceptions for specific addresses. These filters apply to automatic detection.",
    "پسوندها و سایت‌های مستثنا را با فاصله جدا کنید. ستاره جای هر رشته‌ای می‌نشیند.|برای نشانی‌های خاص، ویرایش فهرست را بزنید. فیلترها برای شناسایی خودکار هستند.",
  ],
  [
    "saveTo",
    "saveTo",
    "Save To",
    "مسیر ذخیره",
    "Select a category. Use New or Edit for its rules. Browse sets the destination folder.|Temporary directory holds parts of new downloads. Existing transfers keep their original location.",
    "دسته را انتخاب کنید. با جدید و ویرایش، قوانین را تنظیم کنید و از انتخاب پوشه برای تغییر مقصد استفاده کنید.|قطعات دانلودهای جدید در پوشهٔ موقت ذخیره می‌شوند. مسیر فایل‌های قبلی حفظ می‌شود.",
  ],
  [
    "downloadPrefs",
    "preferences",
    "Download preferences",
    "تنظیمات دانلود",
    "Use the first Edit button to set how progress opens or restore hidden tabs.|Choose how to handle repeated links. Early download prefetches up to 256 KiB when the server supports safe resumption.|The lower Edit button lets you choose a local scanner. [File] stands for the downloaded file.",
    "با دکمهٔ ویرایش بالا حالت نمایش پنجرهٔ پیشرفت را تعیین کنید یا زبانه‌ها را برگردانید.|برای لینک تکراری رفتار دلخواه را انتخاب کنید. شروع زودهنگام در سرور سازگار تا ۲۵۶ کیبی‌بایت داده را پیش از تأیید دریافت می‌کند.|با ویرایش پایین ویروس‌یاب محلی را انتخاب کنید. عبارت [File] جای مسیر فایل دانلودشده است.",
  ],
  [
    "logins",
    "sites",
    "Sites Logins",
    "ورود به سایت‌ها",
    "Choose New. Enter the HTTPS host and an optional directory, then the login details.|Saved passwords are protected by Windows for this account. The most specific matching HTTPS directory takes priority.",
    "جدید را بزنید. میزبان HTTPS، مسیر اختیاری و اطلاعات ورود را بنویسید.|رمز ذخیره‌شده با حساب ویندوز محافظت می‌شود. از میان مسیرهای منطبق، دقیق‌ترین مسیر HTTPS اولویت دارد.",
  ],
  [
    "dial",
    "dial",
    "Dial Up / VPN",
    "اتصال تلفنی و VPN",
    "Choose an existing Windows profile. Apply requests a connection immediately.|Set a delay and retry count for an unavailable line. Zero retries means repeating until connected or NDM exits.",
    "یکی از اتصال‌های موجود ویندوز را انتخاب کنید. اعمال همان لحظه درخواست اتصال می‌دهد.|فاصله و تعداد تلاش برای خطوط مشغول را تعیین کنید. صفر یعنی تکرار تا اتصال یا خروج از برنامه.",
  ],
  [
    "events",
    "sounds",
    "Sound settings",
    "صداها",
    "Tick an event to select a WAV file. Cancel leaves it off.|Click the event name to select the row. Browse replaces its sound. Play previews it.",
    "رویداد را تیک بزنید و فایل WAV انتخاب کنید. لغو انتخاب آن را خاموش می‌گذارد.|برای انتخاب ردیف روی نام رویداد بزنید. با انتخاب فایل صدا را عوض کنید و با پخش آن را بشنوید.",
  ],
  [
    "lists",
    "export",
    "Import and export",
    "ورود و خروج فهرست",
    "In Tasks choose Export, then a text file for links only or an NDM export file for file names and links.|Choose the current queue, selected rows or all files. Confirm and select a file location.|Use Import to review a list before adding it. Keep lists containing private links in a safe place.",
    "در وظایف، خروجی را باز کنید. فایل متنی برای لینک‌ها و فایل خروجی NDM برای نام و لینک مناسب است.|صف جاری، ردیف‌های انتخاب‌شده یا همهٔ فایل‌ها را تعیین کنید و محل ذخیره را انتخاب کنید.|برای بررسی و افزودن فهرست ذخیره‌شده، ورود را بزنید. فایل دارای لینک خصوصی را در جای امن نگه دارید.",
  ],
  [
    "toolbar",
    "tools",
    "Customize Toolbar",
    "چیدمان نوار ابزار",
    "Open View, then Toolbar and Customize. Select an available button or separator and press Add.|Select a current button to move or remove it. Changes appear immediately.|Use Reset for the original layout. Choose large or small buttons and a style from Toolbar.",
    "در نمایش، نوار ابزار و سپس سفارشی‌سازی را باز کنید. از سمت چپ دکمه یا جداکننده را انتخاب و اضافه کنید.|برای جابه‌جایی یا حذف، مورد را از فهرست سمت راست انتخاب کنید. نتیجه بلافاصله اعمال می‌شود.|بازنشانی، چیدمان اصلی را برمی‌گرداند. اندازه و سبک را از منوی نوار ابزار انتخاب کنید.",
  ],
  [
    "columns",
    "columns",
    "Columns and fonts",
    "ستون‌ها و قلم",
    "Open Customize URL List from View. Check the columns to display and move them into order.|Select a column to set its width in pixels. Press OK to apply.|Drag a column boundary for a quick resize. The Font menu changes the list font and restores the default.",
    "در نمایش، ستون‌های فهرست را باز کنید. ستون‌های دلخواه را تیک بزنید و جابه‌جا کنید.|برای تعیین عرض به پیکسل، ستون را انتخاب کنید و سپس تأیید بزنید.|برای تغییر سریع عرض، مرز ستون را بکشید. از منوی قلم می‌توانید قلم فهرست را عوض کنید یا حالت پیش‌فرض را برگردانید.",
  ],
  [
    "tray",
    "preferences",
    "Language and tray icon",
    "زبان و نماد کنار ساعت",
    "Open Language under View. Scroll to the language you want. Button positions stay the same.|Close the main window to keep downloading in the background. Click the tray icon once to restore the window.|Right-click the icon for the speed limiter or Exit. If the icon is hidden, closing minimizes the application to the taskbar.",
    "در نمایش، زبان را باز کنید و در فهرست پیمایش کنید. جای دکمه‌ها هنگام تغییر زبان ثابت می‌ماند.|با بستن پنجرهٔ اصلی، دانلود در پس‌زمینه ادامه می‌یابد. برای بازگرداندن برنامه یک بار روی پسته کنار ساعت کلیک کنید.|برای محدودیت سرعت یا خروج کامل، روی پسته راست‌کلیک کنید. اگر نمایش نماد را غیرفعال کرده باشید، بستن پنجره برنامه را در نوار وظیفه کوچک می‌کند.",
  ],
  [
    "tip",
    "tasks",
    "Keyboard shortcuts",
    "میان‌برها و نکته‌ها",
    "Use Ctrl+A to select visible rows and Ctrl+F to find a file. Press F3 to find the next match.|Press Space to pause or resume a selection. Press Enter to open download details.|Choose Show drop target in Tasks. Drag its title bar to move it. Each new link joins the same batch until you confirm or cancel.",
    "برای انتخاب همهٔ سطرهای قابل‌مشاهده Ctrl+A و برای جستجو Ctrl+F را بزنید. F3 نتیجهٔ بعدی را نشان می‌دهد.|با فاصله، دانلود انتخابی را متوقف کنید یا ادامه دهید. Enter پنجرهٔ وضعیت را باز می‌کند.|از منوی وظایف، نمایش محل رها کردن لینک را بزنید. پنجره را از نوار بالا جابه‌جا کنید. تا تأیید یا لغو، هر لینک جدید به همان فهرست گروهی اضافه می‌شود.",
  ],
  [
    "support",
    "languages",
    "Help and support",
    "راهنما و حمایت مالی",
    "Use Help to open the project page, contact support or see releases on GitHub.|Tell a friend creates an email draft. Review the recipient and message in your mail app before sending.|Open Registration for donation links. Use the copy button beside the address you need. Nut is free to use.",
    "از راهنما به صفحهٔ پروژه، پشتیبانی یا انتشارهای گیت‌هاب بروید.|معرفی به دوست پیش‌نویس ایمیل را باز می‌کند. پیش از ارسال، گیرنده و متن را در برنامهٔ ایمیل بررسی کنید.|برای دیدن نشانی‌های حمایت مالی، ثبت برنامه را باز کنید. کنار هر نشانی دکمهٔ کپی قرار دارد. استفاده از Nut رایگان است.",
  ],
];

let chapterIndex = 0,
  original = false;
function guideForm() {
  page = "guide";
  chapterIndex = Math.max(
    0,
    chapters.findIndex(([id]) => id === params.topic),
  );
  root.className = "manual";
  root.innerHTML = `<section class="bookIndex"><h2>${esc(tr("Help contents", "فهرست راهنما"))}</h2><input id="bookSearch" type="search" dir="auto" placeholder="${esc(tr("Search", "جستجو"))}"><div id="bookList"></div></section>
 <section class="bookPage"><header><b>Nut Download Manager</b><span id="counter"></span>${language !== "en" ? '<button id="original">English</button>' : ""}</header><article id="chapter"></article><div class="controls"><button id="prev">${esc(tr("Previous", "قبلی"))}</button><button id="next">${esc(tr("Next", "بعدی"))}</button>${btn("close")}</div></section>
 <dialog id="zoom"><button aria-label="${esc(t("close"))}">×</button><img alt=""></dialog>`;
  $("bookSearch").oninput = guideList;
  $("bookSearch").onkeydown = (e) => {
    if (e.key === "Enter") $("bookList").querySelector("button")?.click();
  };
  $("prev").onclick = () => openChapter(chapterIndex - 1);
  $("next").onclick = () => openChapter(chapterIndex + 1);
  if ($("original"))
    $("original").onclick = () => {
      original = !original;
      $("original").textContent = original ? languages.find(([code]) => code === language)[1] : "English";
      openChapter(chapterIndex);
    };
  $("zoom").onclick = () => $("zoom").close();
  window.addEventListener(
    "keydown",
    (ev) => {
      if ($("zoom").open && ev.key === "Escape") {
        ev.stopImmediatePropagation();
        ev.preventDefault();
        $("zoom").close();
      }
      if (ev.ctrlKey && ev.code === "KeyF") {
        ev.preventDefault();
        $("bookSearch").focus();
        $("bookSearch").select();
      }
    },
    true,
  );
  openChapter(chapterIndex);
}
function guideList() {
  const q = val("bookSearch").toLowerCase(),
    list = $("bookList");
  list.replaceChildren();
  chapters.forEach(([id, key, en, ir, steps, persian], index) => {
    const title = original ? en : tr(en, ir);
    if (
      q &&
      ![title, en, id, ...steps.split("|").map((v, i) => tr(v, persian.split("|")[i])), steps]
        .join(" ")
        .toLowerCase()
        .includes(q)
    )
      return;
    const b = document.createElement("button");
    b.textContent = title;
    b.dir = "auto";
    b.title = title;
    b.classList.toggle("current", index === chapterIndex);
    b.onclick = () => openChapter(index);
    list.append(b);
  });
  if (!list.children.length) list.textContent = tr("No results", "نتیجه‌ای یافت نشد");
  list.querySelector(".current")?.scrollIntoView({ block: "nearest" });
}
function openChapter(i) {
  chapterIndex = i;
  const [id, key, en, ir, steps, faSteps] = chapters[i];
  guideList();
  $("counter").textContent = `${i + 1} / ${chapters.length}`;
  $("prev").disabled = !i;
  $("next").disabled = i === chapters.length - 1;
  const article = $("chapter"),
    title = original ? en : tr(en, ir);
  article.dir = !original && ["fa", "ar", "he"].includes(language) ? "rtl" : "ltr";
  article.innerHTML = `<h1>${esc(title)}</h1><ol>${steps
    .split("|")
    .map((step, n) => `<li>${esc(original ? step : tr(step, faSteps.split("|")[n]))}</li>`)
    .join("")}</ol>
 ${id === "browser" ? btn("guide", tr("Open setup instructions", "باز کردن دستور نصب")) : ""}
 <figure><button id="illustration" title="${esc(tr("Zoom", "بزرگ‌نمایی"))}"><img id="guidePhoto" alt="${esc(title)}"></button></figure>`;
  article.scrollTop = 0;
  $("illustration").onclick = () => {
    if (!$("guidePhoto").src) return;
    const image = $("zoom").querySelector("img");
    image.src = $("guidePhoto").src;
    image.alt = title;
    $("zoom").showModal();
  };
  send("guideImage", { key });
}
function renderGuideImage(reply) {
  if (reply.key === chapters[chapterIndex][1]) $("guidePhoto").src = "data:image/png;base64," + reply.data;
}
function donationForm() {
  page = "donate";
  root.className = "donation";
  root.innerHTML = `<h2>Nut Download Manager</h2><p dir="auto">${esc(tr("Nut Download Manager does not require registration or a product key.", "Nut Download Manager به ثبت یا کلید فعال‌سازی نیاز ندارد."))}</p>
 <fieldset><legend>${esc(tr("Support the project", "حمایت مالی از پروژه"))}</legend><div id="addresses"></div></fieldset><div class="controls">${btn("close")}</div>`;
  send("donations");
}
function renderDonations(items) {
  const box = $("addresses");
  box.replaceChildren();
  for (const entry of items) {
    if (!entry || typeof entry.value !== "string" || !entry.value.trim()) continue;
    const line = document.createElement("div"),
      field = document.createElement("input"),
      copy = document.createElement("button"),
      label = document.createElement("label");
    const title = String(entry.label || "");
    label.textContent =
      title === "Donation link"
        ? tr("Donation link", "لینک حمایت")
        : title === "Wallet address"
          ? tr("Wallet address", "آدرس کیف پول")
          : title;
    field.readOnly = true;
    field.dir = "ltr";
    field.value = entry.value.trim();
    field.title = field.value;
    field.onfocus = () => field.select();
    label.append(field);
    copy.textContent = tr("Copy", "کپی");
    copy.onclick = () => send("copyText", { text: field.value });
    line.append(label, copy);
    box.append(line);
  }
  if (!box.children.length) box.textContent = tr("No addresses configured", "هنوز نشانی‌ای ثبت نشده است.");
}
