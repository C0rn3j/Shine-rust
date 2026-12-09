// SDL3 creates WebGL contexts directly, bypassing the older Browser callback
// that Emscripten's legacy fixed-function emulation uses for initialization.
mergeInto(LibraryManager.library, {
  shine_web_init_legacy_gl__deps: ['$GLImmediate', '$Browser'],
  shine_web_init_legacy_gl: function() {
    Browser.useWebGL = true;
    GLImmediate.init();
  }
});
