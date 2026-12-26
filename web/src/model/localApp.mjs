export const LocalApp = Object.freeze({
  Portal: "portal",
  Dashboard: "ui",
});

export const BrowserEvent = Object.freeze({
  LoginRequired: "ws:login-required",
});

export const pairCommand = (app) => "ws " + app + " browser pair";
