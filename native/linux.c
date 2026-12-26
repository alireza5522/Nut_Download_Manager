#include "desktop.h"
#include <gtk/gtk.h>
#include <webkit2/webkit2.h>
#include <libsecret/secret.h>

static GHashTable *windows;
static GtkStatusIcon *tray;
static GtkWidget *menu;
static WebKitWebContext *context;
static GdkPixbuf *logo;
static guint idle;
static GtkWindow *lookup(uint32_t id) { return g_hash_table_lookup(windows,GUINT_TO_POINTER(id)); }

static gboolean tick(gpointer unused) {
    if (!nut_tick()) { gtk_main_quit(); return G_SOURCE_REMOVE; }
    return G_SOURCE_CONTINUE;
}
static gboolean flush(gpointer unused) {
    idle=0;
    tick(NULL);
    return G_SOURCE_REMOVE;
}
static void post(uint32_t id,const char *json) {
    nut_post(id,json);
    if (!idle) idle=g_idle_add(flush,NULL);
}
static void message(WebKitUserContentManager *manager,WebKitJavascriptResult *result,gpointer key) {
    JSCValue *v=webkit_javascript_result_get_js_value(result);
    if (!jsc_value_is_string(v)) return;
    char *text=jsc_value_to_string(v);
    post(GPOINTER_TO_UINT(key),text);
    g_free(text);
}
static gboolean policy(WebKitWebView *view,WebKitPolicyDecision *decision,WebKitPolicyDecisionType kind,gpointer unused) {
    if (kind==WEBKIT_POLICY_DECISION_TYPE_RESPONSE) return FALSE;
    WebKitNavigationAction *a=webkit_navigation_policy_decision_get_navigation_action(WEBKIT_NAVIGATION_POLICY_DECISION(decision));
    const char *uri=webkit_uri_request_get_uri(webkit_navigation_action_get_request(a));
    if (kind==WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION && g_strcmp0(uri,"about:blank")==0) return FALSE;
    webkit_policy_decision_ignore(decision);
    return TRUE;
}
static gboolean closing(GtkWidget *widget,GdkEvent *event,gpointer key) {
    post(GPOINTER_TO_UINT(key),"{\"op\":\"close\",\"cancelled\":true}");
    return TRUE;
}
static void tray_command(GtkWidget *item,gpointer json) { post(1,json); }
static void tray_menu(GtkStatusIcon *icon,guint button,guint time,gpointer unused) {
    gtk_menu_popup(GTK_MENU(menu),NULL,NULL,gtk_status_icon_position_menu,icon,button,time);
}
static void item(const char *name,const char *json) {
    GtkWidget *entry=gtk_menu_item_new_with_label(name);
    g_signal_connect(entry,"activate",G_CALLBACK(tray_command),(gpointer)json);
    gtk_menu_shell_append(GTK_MENU_SHELL(menu),entry);
}

static GdkPixbuf *load_icon(const unsigned char *icon,size_t length) {
    GdkPixbufLoader *loader=gdk_pixbuf_loader_new();
    GdkPixbuf *image=NULL;
    if (gdk_pixbuf_loader_write(loader,icon,length,NULL) && gdk_pixbuf_loader_close(loader,NULL))
        image=g_object_ref(gdk_pixbuf_loader_get_pixbuf(loader));
    g_object_unref(loader);
    return image;
}
void nut_tray(const unsigned char *icon,size_t length) {
    GdkPixbuf *image=load_icon(icon,length);
    if (image) {
        gtk_status_icon_set_from_pixbuf(tray,image);
        g_object_unref(image);
    }
}
int nut_init(const unsigned char *icon,size_t length) {
    if (!gtk_init_check(NULL,NULL)) return 0;
    g_set_application_name("Nut Download Manager");
    windows=g_hash_table_new(g_direct_hash,g_direct_equal);
    context=webkit_web_context_new_ephemeral();
    webkit_web_context_set_cache_model(context,WEBKIT_CACHE_MODEL_DOCUMENT_VIEWER);
    logo=load_icon(icon,length);
    if (logo) gtk_window_set_default_icon(logo);
    tray=logo ? gtk_status_icon_new_from_pixbuf(logo) : gtk_status_icon_new_from_icon_name("folder-download");
    gtk_status_icon_set_tooltip_text(tray,"Nut Download Manager");
    menu=gtk_menu_new();
    item("Show Nut","{\"op\":\"tray\"}");
    item("Add URL","{\"op\":\"tray\",\"command\":\"add\"}");
    item("Speed limiter","{\"op\":\"tray\",\"command\":\"speed\"}");
    item("Enable speed limit","{\"op\":\"tray\",\"command\":\"limit:on\"}");
    item("Disable speed limit","{\"op\":\"tray\",\"command\":\"limit:off\"}");
    item("Drop target","{\"op\":\"tray\",\"command\":\"drop\"}");
    item("Help","{\"op\":\"tray\",\"command\":\"help\"}");
    item("About Nut","{\"op\":\"tray\",\"command\":\"about\"}");
    item("License","{\"op\":\"tray\",\"command\":\"license\"}");
    item("Exit","{\"op\":\"quit\"}");
    gtk_widget_show_all(menu);
    g_signal_connect(tray,"activate",G_CALLBACK(tray_command),"{\"op\":\"tray\"}");
    g_signal_connect(tray,"popup-menu",G_CALLBACK(tray_menu),NULL);
    gtk_status_icon_set_visible(tray,TRUE);
    return 1;
}
void nut_loop(void) {
    g_timeout_add(125,tick,NULL);
    gtk_main();
    gtk_status_icon_set_visible(tray,FALSE);
}

void nut_window(uint32_t id,uint32_t parent,const char *kind,const char *title,int w,int h,const char *html) {
    gpointer key=GUINT_TO_POINTER(id);
    GtkWindow *win=GTK_WINDOW(gtk_window_new(GTK_WINDOW_TOPLEVEL));
    g_hash_table_insert(windows,key,win);
    gtk_window_set_title(win,title);
    gtk_window_set_default_size(win,w,h);
    if (!strcmp(kind,"complete")) gtk_window_set_resizable(win,FALSE);
    if (parent) {
        gtk_window_set_transient_for(win,lookup(parent));
        gtk_window_set_modal(win,TRUE);
        gtk_window_set_position(win,GTK_WIN_POS_CENTER_ON_PARENT);
    } else gtk_window_set_position(win,GTK_WIN_POS_CENTER);
    if (!strcmp(kind,"progress") || !strcmp(kind,"drop")) gtk_window_set_decorated(win,FALSE);
    if (!strcmp(kind,"drop")) gtk_window_set_keep_above(win,TRUE);
    WebKitUserContentManager *manager=webkit_user_content_manager_new();
    g_signal_connect(manager,"script-message-received::nut",G_CALLBACK(message),key);
    webkit_user_content_manager_register_script_message_handler(manager,"nut");
    WebKitWebView *view=g_object_new(WEBKIT_TYPE_WEB_VIEW,"web-context",context,"user-content-manager",manager,NULL);
    g_object_unref(manager);
    g_signal_connect(view,"decide-policy",G_CALLBACK(policy),NULL);
    g_signal_connect(view,"context-menu",G_CALLBACK(gtk_true),NULL);
    g_signal_connect(win,"delete-event",G_CALLBACK(closing),key);
    gtk_container_add(GTK_CONTAINER(win),GTK_WIDGET(view));
    gtk_widget_show(GTK_WIDGET(view));
    webkit_web_view_load_html(view,html,"about:blank");
}
void nut_script(uint32_t id,const char *source) {
    GtkWindow *win=lookup(id);
    if (!win) return;
    WebKitWebView *view=WEBKIT_WEB_VIEW(gtk_bin_get_child(GTK_BIN(win)));
    webkit_web_view_evaluate_javascript(view,source,-1,NULL,NULL,NULL,NULL,NULL);
}
int nut_action(uint32_t id,const char *op,const char *title,int w,int h) {
    GtkWindow *win=lookup(id);
    if (!win) return 0;
    if (!strcmp(op,"show")) {
        gtk_widget_show_all(GTK_WIDGET(win));
        gtk_window_deiconify(win);
        gtk_window_present(win);
    } else if (!strcmp(op,"close")) {
        g_hash_table_remove(windows,GUINT_TO_POINTER(id));
        gtk_widget_destroy(GTK_WIDGET(win));
    } else if (!strcmp(op,"visible")) return gtk_widget_get_visible(GTK_WIDGET(win));
    else if (!strcmp(op,"resize")) {
        gtk_window_set_title(win,title);
        gtk_window_resize(win,w,h);
    } else if (!strcmp(op,"hide") && gtk_status_icon_is_embedded(tray)) gtk_widget_hide(GTK_WIDGET(win));
    else if (!strcmp(op,"hide") || !strcmp(op,"min") || !strcmp(op,"tray")) {
        gtk_window_iconify(win);
        gtk_widget_show_all(GTK_WIDGET(win));
    }
    else if (!strcmp(op,"max")) {
        if (gtk_window_is_maximized(win)) gtk_window_unmaximize(win);
        else gtk_window_maximize(win);
    } else if (!strcmp(op,"move")) {
        GdkSeat *seat=gdk_display_get_default_seat(gtk_widget_get_display(GTK_WIDGET(win)));
        int x,y;
        gdk_device_get_position(gdk_seat_get_pointer(seat),NULL,&x,&y);
        gtk_window_begin_move_drag(win,1,x,y,GDK_CURRENT_TIME);
    } else if (!strcmp(op,"beep")) gdk_display_beep(gdk_display_get_default());
    return 1;
}
char *nut_dialog(uint32_t id,const char *kind,const char *value) {
    GtkWindow *owner=lookup(id);
    if (!strncmp(kind,"icon",4)) {
        int n=!strcmp(kind,"icon32")?32:16;
        gchar *name=g_strconcat("file.",value,NULL);
        gchar *type=g_content_type_guess(name,NULL,0,NULL);
        GIcon *symbol=g_content_type_get_icon(type);
        GtkIconInfo *info=gtk_icon_theme_lookup_by_gicon(gtk_icon_theme_get_default(),symbol,n,GTK_ICON_LOOKUP_FORCE_SIZE);
        GdkPixbuf *pix=info?gtk_icon_info_load_icon(info,NULL):NULL;
        char *data=NULL;
        if (pix) {
            gchar *buffer=NULL;
            gsize length=0;
            if (gdk_pixbuf_save_to_buffer(pix,&buffer,&length,"png",NULL,NULL)) {
                gchar *encoded=g_base64_encode((const guchar *)buffer,length);
                data=strdup(encoded);
                g_free(encoded);
                g_free(buffer);
            }
            g_object_unref(pix);
        }
        if (info) g_object_unref(info);
        g_object_unref(symbol);
        g_free(type);
        g_free(name);
        return data;
    }
    GtkClipboard *cb=gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    if (!strcmp(kind,"copy")) {
        gtk_clipboard_set_text(cb,value,-1);
        gtk_clipboard_store(cb);
        return strdup("");
    }
    if (!strcmp(kind,"paste")) {
        gchar *text=gtk_clipboard_wait_for_text(cb);
        char *copy=text ? strdup(text) : NULL;
        g_free(text);
        return copy;
    }
    GtkWidget *widget;
    char *result=NULL;
    if (!strcmp(kind,"openWith")) {
        GFile *file=g_file_new_for_path(value);
        widget=gtk_app_chooser_dialog_new(owner,GTK_DIALOG_MODAL,file);
        if (gtk_dialog_run(GTK_DIALOG(widget))==GTK_RESPONSE_OK) {
            GAppInfo *app=gtk_app_chooser_get_app_info(GTK_APP_CHOOSER(widget));
            if (app) {
                GList files={file,NULL,NULL};
                GError *error=NULL;
                if (!g_app_info_launch(app,&files,NULL,&error)) {
                    result=strdup(error ? error->message : "Unable to open the file");
                    g_clear_error(&error);
                }
                g_object_unref(app);
            }
        }
        g_object_unref(file);
    } else if (!strcmp(kind,"confirm") || !strcmp(kind,"alert")) {
        gboolean ask=!strcmp(kind,"confirm");
        widget=gtk_message_dialog_new(owner,GTK_DIALOG_MODAL,ask?GTK_MESSAGE_QUESTION:GTK_MESSAGE_ERROR,
                                      ask?GTK_BUTTONS_YES_NO:GTK_BUTTONS_OK,"%s",value);
        if (ask) gtk_dialog_set_default_response(GTK_DIALOG(widget),GTK_RESPONSE_NO);
        if (gtk_dialog_run(GTK_DIALOG(widget))==GTK_RESPONSE_YES) result=strdup("yes");
    } else if (!strcmp(kind,"font")) {
        widget=gtk_font_chooser_dialog_new("Choose font",owner);
        if (gtk_dialog_run(GTK_DIALOG(widget))==GTK_RESPONSE_OK) {
            PangoFontDescription *font=gtk_font_chooser_get_font_desc(GTK_FONT_CHOOSER(widget));
            if (font) {
                char *s=g_strdup_printf("%d\n%s",pango_font_description_get_size(font)*4/(3*PANGO_SCALE),pango_font_description_get_family(font));
                result=strdup(s);
                g_free(s);
                pango_font_description_free(font);
            }
        }
    } else {
        gboolean save=!strcmp(kind,"save");
        GtkFileChooserAction mode=save?GTK_FILE_CHOOSER_ACTION_SAVE:!strcmp(kind,"folder")?GTK_FILE_CHOOSER_ACTION_SELECT_FOLDER:GTK_FILE_CHOOSER_ACTION_OPEN;
        widget=gtk_file_chooser_dialog_new("Nut Download Manager",owner,mode,"Cancel",GTK_RESPONSE_CANCEL,save?"Save":"Select",GTK_RESPONSE_ACCEPT,NULL);
        GtkFileChooser *picker=GTK_FILE_CHOOSER(widget);
        if (save) {
            gtk_file_chooser_set_do_overwrite_confirmation(picker,TRUE);
            gchar *name=g_path_get_basename(value);
            gtk_file_chooser_set_current_name(picker,name);
            g_free(name);
        }
        if (g_path_is_absolute(value)) {
            gchar *dir=g_file_test(value,G_FILE_TEST_IS_DIR)?g_strdup(value):g_path_get_dirname(value);
            gtk_file_chooser_set_current_folder(picker,dir);
            g_free(dir);
        }
        if (gtk_dialog_run(GTK_DIALOG(widget))==GTK_RESPONSE_ACCEPT) {
            gchar *p=gtk_file_chooser_get_filename(picker);
            if (p) result=strdup(p);
            g_free(p);
        }
    }
    gtk_widget_destroy(widget);
    return result;
}
char *nut_secret(const char *key,const char *value) {
    static const SecretSchema schema={"app.nut.download",SECRET_SCHEMA_NONE,{{"id",SECRET_SCHEMA_ATTRIBUTE_STRING},{NULL,0}}};
    if (value) {
        gboolean saved=secret_password_store_sync(&schema,SECRET_COLLECTION_DEFAULT,"Nut Download Manager",value,NULL,NULL,"id",key,NULL);
        return saved ? strdup("") : NULL;
    }
    gchar *pass=secret_password_lookup_sync(&schema,NULL,NULL,"id",key,NULL);
    if (!pass) return NULL;
    char *result=strdup(pass);
    secret_password_free(pass);
    return result;
}
