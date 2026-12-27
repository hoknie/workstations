import React, {
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
} from "react";
import { LogIn, Waypoints } from "lucide-react";

import { OfflinePortal } from "#portal/OfflinePortal";
import { Portal } from "#portal/Portal";

import { BrowserLogin } from "#app/BrowserLogin";

import { AppearanceControls } from "#ui/AppearanceControls";

import { locale, subscribeLanguage, t } from "#i18n";

import { LocalApp } from "#model/localApp";
import { clearOffline, offlineIndex } from "#model/portal";
import { IdentityField } from "#model/portalTypes";

import { forgetBrowser } from "#api/browser";
import { forgetToken, portalApi, repeatLogin } from "#api/portal";
import { discardShell } from "#api/portalShell";

const language = () => locale;
export function PortalSession({ credentials }) {
  const team = document.documentElement.hasAttribute("data-team");
  const [token, setToken] = useState(credentials.token);
  const [pair, setPair] = useState(credentials.pair);
  const bootstrap = team && credentials.bootstrap;
  const invite = team && credentials.invite;
  const lang = useSyncExternalStore(subscribeLanguage, language, language);
  const [setup, configure] = useState(null);
  const [offline, setOffline] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [me, setMe] = useState(null);
  const [message, setMessage] = useState("");
  const [loading, setLoading] = useState(true);
  const api = useMemo(
    () =>
      portalApi(token, () => {
        forgetToken();
        clearOffline();
        discardShell();
        setOffline(false);
        setMe(null);
        if (!team) setToken("");
        setMessage(team ? t("portal.signInAgainToContinue") : "");
      }),
    [token],
  );
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  useEffect(() => {
    if (bootstrap) {
      api("/bootstrap", { bootstrap })
        .then((info) => {
          if (!info.configured) configure(info);
        })
        .catch((e) => setMessage(e.message))
        .finally(() => setLoading(false));
      return;
    }
    if (invite || !token) {
      setLoading(false);
      return;
    }
    const controller = new AbortController();
    let timer;
    api("/me", undefined, { signal: controller.signal })
      .then((user) => {
        setOffline(false);
        setMe(user);
      })
      .catch((e) => {
        if (controller.signal.aborted) return;
        if (e.unavailable && offlineIndex()) {
          setOffline(true);
          timer = setTimeout(() => setAttempt((n) => n + 1), 15000);
          return;
        }
        setOffline(false);
        if (e.status !== 401) setMessage(e.message);
      })
      .finally(() => setLoading(false));
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [api, attempt]);
  async function login(event) {
    event.preventDefault();
    if (!bootstrap && !invite) {
      location.assign("/api/portal/login");
      return;
    }
    setLoading(true);
    try {
      if (setup) {
        const oidc = Object.fromEntries(
          [...new FormData(event.currentTarget)].filter(([, v]) => v.trim()),
        );
        await api("/bootstrap", { bootstrap, oidc });
        configure(null);
      }
      const { url } = await api(
        "/login",
        bootstrap ? { bootstrap } : { invite },
      );
      location.assign(url);
    } catch (e) {
      setMessage(e.message);
      setLoading(false);
    }
  }
  async function logout(reauth = false) {
    try {
      if (me.team) await api("/logout", {});
      else await forgetBrowser(LocalApp.Portal);
    } catch (e) {
      setMessage(e.message);
    } finally {
      forgetToken();
      clearOffline();
      discardShell();
      if (reauth) repeatLogin();
      else location.replace("/");
    }
  }
  if (!team && !token)
    return (
      <BrowserLogin
        app={LocalApp.Portal}
        initialCode={pair}
        onDenied={() => {
          clearOffline();
          discardShell();
        }}
        renderOffline={(retry) => <OfflinePortal retry={retry} personal />}

        onLogin={(key) => {
          setPair(null);
          setLoading(true);
          setToken(key);
        }}
      />
    );
  if (offline) return <OfflinePortal retry={() => setAttempt((n) => n + 1)} />;
  if (me)
    return (
      <Portal
        me={me}
        api={api}
        logout={() => logout()}
        reauthenticate={() => logout(true)}
        token={token}
      />
    );
  return (
    <main className="uiLogin">
      <section className="uiLoginPanel">
        <div className="brand">
          <b>
            <Waypoints />
          </b>
          {t("portal.workstationPortal")}
        </div>
        <h1>
          {loading
            ? t("portal.connecting")
            : !team
              ? t("portal.personalPortal")
              : bootstrap
                ? t("portal.setUpYourOrganization")
                : invite
                  ? t("portal.acceptInvitation")
                  : t("portal.signIn")}
        </h1>
        {message && <p role="alert">{message}</p>}
        {!loading && (
          <>
            {team && (
              <form onSubmit={login} className="uiStack">
                {setup && (
                  <>
                    <p>{t("portal.redirectUri")}</p>
                    <pre>{setup.redirect_uri}</pre>
                    {[
                      IdentityField.Issuer,
                      IdentityField.ClientId,
                      IdentityField.ClientSecret,
                      IdentityField.GroupsClaim,
                      IdentityField.Scope,
                    ].map((name) => (
                      <label className="uiField" key={name}>
                        {name}
                        <input
                          type={
                            name === IdentityField.ClientSecret
                              ? "password"
                              : name === IdentityField.Issuer
                                ? "url"
                                : "text"
                          }
                          autoComplete="off"
                          name={name}
                          required={[
                            IdentityField.Issuer,
                            IdentityField.ClientId,
                          ].includes(name)}
                        />
                      </label>
                    ))}
                  </>
                )}
                <button className="primary">
                  <LogIn />
                  {t("portal.continueWithSingleSignOn")}
                </button>
              </form>
            )}
          </>
        )}
        <div className="controls">
          <AppearanceControls />
        </div>
      </section>
    </main>
  );
}
