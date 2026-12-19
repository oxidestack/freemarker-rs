#!/usr/bin/env python3
"""Writes tests/render/keycloak.json: driver templates that import the macro files Keycloak 26.5.3's login.ftl imports
(keycloak.v2: template.ftl, field.ftl, buttons.ftl, social-providers.ftl; base: passkeys.ftl), copied verbatim under
tests/keycloak-themes/, and call their macros against JSON data models with stub beans (`{"$method": ...}`, see
reference/Reference.java). The real beans are keycloak-rs's; these stand in for them.

Run from the repository root, then record: python3 generators/keycloak_render_cases.py &&
python3 generators/record_render.py keycloak
"""
import copy
import json
import pathlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
V2 = "tests/keycloak-themes/keycloak.v2/login"
BASE = "tests/keycloak-themes/base/login"

ECHO = {"$method": {"$echo": True}}

PROPERTIES = {k: k + "-cls" for k in [
    "kcHtmlClass", "kcBodyClass", "kcLogin", "kcLoginContainer", "kcLoginMain", "kcLoginMainHeader",
    "kcLoginMainTitle", "kcLoginMainHeaderUtilities", "kcInputClass", "kcFormControlUtilClass",
    "kcFormControlToggleIcon", "kcLoginMainBody", "kcContentWrapperClass", "kcLabelWrapperClass",
    "kcInputHelperTextItemTextClass", "kcInputRequiredClass", "kcFormClass", "kcAlertClass", "kcAlertIconClass",
    "kcFeedbackSuccessIcon", "kcFeedbackWarningIcon", "kcFeedbackErrorIcon", "kcFeedbackInfoIcon", "kcAlertTitleClass",
    "kcButtonSecondaryClass", "kcButtonBlockClass", "kcMarginTopClass", "kcLoginMainFooter", "kcLoginMainFooterBand",
    "kcLoginMainFooterBandItem", "kcInputGroup", "kcInputGroupItemClass", "kcFill", "kcFormReadOnlyClass",
    "kcFormPasswordVisibilityButtonClass", "kcDarkModeClass", "kcFormGroupClass", "kcFormGroupLabelClass",
    "kcFormLabelClass", "kcFormLabelTextClass", "kcFormHelperTextClass", "kcInputHelperTextClass",
    "kcInputHelperTextItemClass", "kcError", "kcInputErrorMessageClass", "kcInputErrorIconStatusClass",
    "kcInputErrorIconClass", "kcFormPasswordVisibilityIconShow", "kcFormPasswordVisibilityIconHide",
    "kcCodeClipboardCopyClass", "kcCodeClipboardCopyGroupClass", "kcAngleDownIconClass", "kcAngleRightIconClass",
    "kcExpandedClass", "kcCheckIconClass", "kcCopyIconClass", "kcCodeClipboardCopyContentClass", "kcCheckboxClass",
    "kcCheckboxInputClass", "kcCheckboxLabelClass", "kcCheckboxLabelRequiredClass", "kcFormActionGroupClass",
    "kcButtonPrimaryClass", "kcLoginMainFooterHelperText", "kcFormSocialAccountSectionClass",
    "kcFormSocialAccountListClass", "kcFormSocialAccountListGridClass", "kcFormSocialAccountGridItem",
    "kcFormSocialAccountListItemClass", "kcFormSocialAccountListButtonDisabledClass",
    "kcFormSocialAccountListButtonClass", "kcFormSocialAccountNameClass",
]}
PROPERTIES.update({
    "meta": "viewport==width=device-width referrer==no-referrer",
    "stylesCommon": "vendor/patternfly-v5/patternfly.min.css vendor/patternfly-v5/patternfly-addons.css",
    "styles": "css/styles.css",
    "scripts": "",
    "kcInputClass": "pf-v5-c-form-control \"q\"&",
})

BASE_MODEL = {
    "properties": PROPERTIES,
    "msg": ECHO,
    "kcSanitize": ECHO,
    "lang": "en",
    "pageId": "login",
    "darkMode": True,
    "realm": {"displayName": "Acme <Corp>", "displayNameHtml": "<b>Acme</b>", "internationalizationEnabled": False,
              "loginWithEmailAllowed": True, "registrationEmailAsUsername": False, "password": True,
              "registrationAllowed": True, "resetPasswordAllowed": True, "rememberMe": True},
    "url": {"resourcesPath": "/resources/abc/login/keycloak.v2", "resourcesCommonPath": "/resources/abc/common/keycloak",
            "ssoLoginInOtherTabsUrl": "http://localhost:8080/realms/acme/login-actions/switch?x=\"1\"&y=</script>",
            "loginAction": "http://localhost:8080/realms/acme/login-actions/authenticate?session_code=a&b=c",
            "loginRestartFlowUrl": "/realms/acme/login-actions/restart?client_id=app&tab_id=t",
            "loginResetCredentialsUrl": "/realms/acme/login-actions/reset-credentials"},
    "auth": {"showUsername": {"$method": {"": False}}, "showResetCredentials": {"$method": {"": False}},
             "showTryAnotherWayLink": {"$method": {"": False}}, "attemptedUsername": "alice<script>"},
    "messagesPerField": {"get": {"$method": {"username": "Invalid username.", "*": ""}},
                         "existsError": {"$method": {"username,password": True, "*": False}},
                         "getFirstError": {"$method": {"username,password": "Invalid username or password."}}},
    "locale": {"currentLanguageTag": "de", "rtl": False,
               "supported": [{"label": "English", "url": "/x?kc_locale=en", "languageTag": "en"},
                             {"label": "Deutsch", "url": "/x?kc_locale=de", "languageTag": "de"},
                             {"label": "Español", "url": "/x?kc_locale=es", "languageTag": "es"},
                             {"label": "日本語", "url": "/x?kc_locale=ja", "languageTag": "ja"}]},
}

LAYOUT_BODY = ("<#if section = \"header\">Sign in to ${realm.displayName}<#elseif section = \"form\"><form>F</form>"
               "<#elseif section = \"info\">Info <b>here</b><#elseif section = \"socialProviders\">SP"
               "<#elseif section = \"show-username\">SU</#if>")


def model(**changes):
    m = copy.deepcopy(BASE_MODEL)
    for path, value in changes.items():
        cur = m
        keys = path.split("__")
        for k in keys[:-1]:
            cur = cur[k]
        if value is None:
            cur.pop(keys[-1], None)
        else:
            cur[keys[-1]] = value
    return m


def layout(args):
    return f"<#import \"template.ftl\" as layout><@layout.registrationLayout {args}; section>{LAYOUT_BODY}</@layout.registrationLayout>"


def main():
    cases = []

    def add(name, d, source, m):
        cases.append({"name": name, "template": "driver.ftl", "dir": d, "source": source, "model": m})

    # template.ftl
    add("template-defaults", V2, layout(""), model())
    add("template-info-message", V2, layout("displayInfo=true displayMessage=true"),
        model(message={"type": "error", "summary": "Invalid <username> & \"password\"."}))
    add("template-warning-app-initiated", V2, layout("displayMessage=true"),
        model(message={"type": "warning", "summary": "Warn"}, isAppInitiatedAction=True))
    add("template-success-required", V2, layout("displayRequiredFields=true"),
        model(message={"type": "success", "summary": "Done"}))
    add("template-info-type", V2, layout(""), model(message={"type": "info", "summary": "FYI"}))
    add("template-i18n", V2, layout("bodyClass=\"x\""),
        model(realm__internationalizationEnabled=True, darkMode=False, locale__rtl=True,
              scripts=["/js/a.js", "/js/b&c.js"], authenticationSession={"authSessionIdHash": "h\"ash"}))
    add("template-show-username", V2, layout("displayRequiredFields=false"),
        model(auth__showUsername={"$method": {"": True}}, realm__loginWithEmailAllowed=False))
    add("template-show-username-required", V2, layout("displayRequiredFields=true"),
        model(auth__showUsername={"$method": {"": True}}, realm__registrationEmailAsUsername=True,
              auth__showTryAnotherWayLink={"$method": {"": True}}))
    add("template-show-username-email", V2, layout(""),
        model(auth__showUsername={"$method": {"": True}}, realm__registrationEmailAsUsername=False))
    add("template-no-properties", V2, layout(""),
        model(properties={"kcInputClass": "i", "kcFormClass": "f", "kcContentWrapperClass": "c",
                          "kcFormControlUtilClass": "u", "kcDarkModeClass": "d"}))
    add("template-no-auth", V2, layout(""), model(auth=None, message={"type": "error", "summary": "E"}))
    add("template-missing-realm", V2, layout(""), model(realm=None))
    add("template-msg-null", V2, layout(""), model(msg={"$method": {}}))
    # field.ftl
    field_src = ("<#import \"field.ftl\" as field>"
                 "<@field.input name=\"username\" label=\"User <name>\" value=\"bob&co\" autofocus=true autocomplete=\"one-time-code\"/>"
                 "<@field.input name=\"email\" label=\"Email\" required=true/>"
                 "<@field.password name=\"password\" label=msg(\"password\") forgotPassword=true autofocus=false>"
                 "<span>nested</span></@field.password>"
                 "<@field.password name=\"password-new\" label=\"New\" error=\"Too short\" value=\"x\"/>"
                 "<@field.clipboard name=\"secret\" label=\"Secret\" value=\"ABC DEF\"/>"
                 "<@field.clipboard name=\"code\" label=\"Code\" ariaLabel=\"Copy code\" readonly=false/>"
                 "<@field.checkbox name=\"rememberMe\" label=msg(\"rememberMe\") value=true required=true/>"
                 "<@field.checkbox name=\"terms\" label=\"Terms\"/>"
                 "<@field.group name=\"g\" label=\"G\" error=\"Err <x>\" required=true>body</@field.group>"
                 "<@field.errorIcon error=\"\"/><@field.errorIcon error=\"e\"/>")
    add("field-all", V2, field_src, model())
    add("field-no-errors", V2, field_src, model(messagesPerField__get={"$method": {"*": ""}}))
    add("field-missing-messagesPerField", V2, "<#import \"field.ftl\" as field><@field.input name=\"u\" label=\"U\"/>",
        model(messagesPerField=None))
    add("field-missing-label", V2, "<#import \"field.ftl\" as field><@field.input name=\"u\"/>", model())
    add("field-unknown-param", V2, "<#import \"field.ftl\" as field><@field.input name=\"u\" label=\"U\" bogus=1/>",
        model())
    # buttons.ftl
    buttons_src = ("<#import \"buttons.ftl\" as buttons>"
                   "<@buttons.actionGroup horizontal=true><@buttons.button label=\"doSubmit\" id=\"kc-submit\" name=\"s\" "
                   "class=[\"kcButtonPrimaryClass\", \"kcButtonBlockClass\"] onclick=\"go()\" data_x=\"1 & 2\"/>"
                   "</@buttons.actionGroup>"
                   "<@buttons.actionGroup><@buttons.buttonLink href=\"/back?a=1&b=2\" label=\"doBack\"/></@buttons.actionGroup>"
                   "<@buttons.button label=\"doCancel\"/>"
                   "<@buttons.loginButton/>")
    add("buttons-all", V2, buttons_src, model())
    add("buttons-missing-property", V2,
        "<#import \"buttons.ftl\" as buttons><@buttons.button label=\"x\" class=[\"noSuchClass\"]/>", model())
    # social-providers.ftl
    providers = [
        {"alias": "google", "displayName": "Google", "loginUrl": "/broker/google/login?x=1&y=2", "providerId": "google",
         "iconClasses": ""},
        {"alias": "gh", "displayName": "GitHub <dev>", "loginUrl": "/broker/gh/login", "providerId": "github",
         "iconClasses": ""},
        {"alias": "li", "displayName": "LinkedIn", "loginUrl": "/broker/li/login", "providerId": "linkedin-openid-connect",
         "iconClasses": ""},
        {"alias": "custom", "displayName": "Custom", "loginUrl": "/broker/custom/login", "providerId": "oidc",
         "iconClasses": "fa fa-key"},
        {"alias": "other", "displayName": "Other", "loginUrl": "/broker/other/login", "providerId": "saml",
         "iconClasses": ""},
    ]
    sp_src = "<#import \"social-providers.ftl\" as identityProviders><@identityProviders.show social=social/>"
    add("social-five", V2, sp_src, model(social={"providers": providers}))
    add("social-two", V2, sp_src, model(social={"providers": providers[:2]}))
    add("social-no-display-name", V2, sp_src,
        model(social={"providers": [{"alias": "x", "loginUrl": "/l", "providerId": "x", "iconClasses": "c",
                                      "displayName": "X"}, {"alias": "y", "loginUrl": "/l", "providerId": "twitter",
                                                            "iconClasses": "", "displayName": "Y"}]}))
    # passkeys.ftl (base)
    pk_src = "<#import \"passkeys.ftl\" as passkeys><@passkeys.conditionalUIData/>"
    pk_model = dict(enableWebAuthnConditionalUI=True, isUserIdentified="false", challenge="abc\"</script>",
                    userVerification="preferred", rpId="localhost", createTimeout=0,
                    authenticators={"authenticators": [{"credentialId": "c1&"}, {"credentialId": "c2"}]})
    add("passkeys-enabled", BASE, pk_src, model(**pk_model))
    add("passkeys-no-authenticators", BASE, pk_src, model(**{**pk_model, "authenticators": None}))
    add("passkeys-disabled", BASE, pk_src, model())
    add("passkeys-timeout-number", BASE, pk_src, model(**{**pk_model, "createTimeout": 1234567}))
    (ROOT / "tests/render/keycloak.json").write_text(json.dumps(cases, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(cases)} cases")


main()
