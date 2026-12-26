// Plain old JavaScript: this page also opens in the Android 4.4 browser.
(function () {
  var match = /[?&]t=([0-9a-f]+)/.exec(location.search);
  var open = document.getElementById("open");
  if (match) {
    open.href = "freemdm://enroll?u=" + encodeURIComponent(location.protocol + "//" + location.host) + "&t=" + match[1];
  } else {
    open.parentNode.style.display = "none";
  }
  if (/^tr/i.test(navigator.language || "")) {
    document.documentElement.lang = "tr";
    document.getElementById("intro").textContent = "Bu Android cihazı uygulama sunucusuna bağlayın.";
    document.getElementById("download").textContent = "Uygulamayı indir ve kur";
    open.textContent = "Bu cihazı bağla";
    document.getElementById("hint").textContent = "Veya cihazda FreeMDM'i açıp aynı QR kodu tekrar okutun.";
  }
})();
