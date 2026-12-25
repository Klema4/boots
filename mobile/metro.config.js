const path = require('path');
const { getDefaultConfig } = require('expo/metro-config');

const config = getDefaultConfig(__dirname);
// Avatars are shared with the desktop app.
config.watchFolders = [path.resolve(__dirname, '../assets')];
module.exports = config;
