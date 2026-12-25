// A release sets its version here. Other builds use the one in app.json.
module.exports = ({ config }) => {
  const version = process.env.BOOTS_VERSION;
  if (!version) return config;
  // 1.4.2 becomes 10402, so a newer version always has a higher number.
  const [major, minor, patch] = version.split(/[.-]/).map(Number);
  const build = major * 10000 + minor * 100 + patch;
  return {
    ...config,
    version,
    ios: { ...config.ios, buildNumber: String(build) },
    android: { ...config.android, versionCode: build },
  };
};
