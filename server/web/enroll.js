// Plain old JavaScript: this page also opens in the Android 4.4 browser.
(function () {
  var match = /[?&]t=([0-9a-f]+)/.exec(location.search);
  var open = document.getElementById("open");
  if (match) {
    open.href = "freemdm://enroll?u=" + encodeURIComponent(location.protocol + "//" + location.host) + "&t=" + match[1];
  } else {
    open.parentNode.style.display = "none";
  }
  // English is in the page itself; other languages come from the files of the admin panel.
  var lang = (navigator.language || "en").slice(0, 2).toLowerCase();
  if (lang === "en") return;
  var request = new XMLHttpRequest();
  request.open("GET", "/lang/" + lang + ".json");
  request.onload = function () {
    if (request.status !== 200) return;
    var texts = JSON.parse(request.responseText);
    var ids = ["intro", "download", "open", "hint"];
    for (var i = 0; i < ids.length; i++) document.getElementById(ids[i]).textContent = texts["enroll_" + ids[i]];
    document.documentElement.lang = lang;
    document.documentElement.dir = lang === "ar" || lang === "ur" ? "rtl" : "ltr";
  };
  request.send();
})();
