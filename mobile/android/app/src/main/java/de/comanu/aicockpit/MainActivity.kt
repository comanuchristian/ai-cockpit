package de.comanu.aicockpit

import android.Manifest
import android.app.Application
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import de.comanu.aicockpit.core.Push
import de.comanu.aicockpit.ui.CockpitApp
import de.comanu.aicockpit.ui.CockpitTheme
import kotlinx.coroutines.launch

/** Startet Firebase und den Mitteilungskanal auch dann, wenn nur der Push-Dienst geweckt wird. */
class CockpitApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        Push.init(this)
    }
}

class MainActivity : ComponentActivity() {
    private val vm: AppViewModel by viewModels()
    private var notificationsEnabled by mutableStateOf(true)

    private val notificationPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) {
        notificationsEnabled = Push.notificationsEnabled(this)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) vm.handleIntent(intent)
        setContent {
            CockpitTheme {
                CockpitApp(
                    vm = vm,
                    onScan = ::scanQr,
                    notificationsEnabled = notificationsEnabled,
                    onRequestNotifications = ::requestNotifications,
                )
            }
        }
        // Stand nur abfragen, solange die App sichtbar ist
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                notificationsEnabled = Push.notificationsEnabled(this@MainActivity)
                vm.pollWhileVisible()
            }
        }
        // Android 13+: einmalig nach der Erlaubnis für Mitteilungen fragen, sobald ein Rechner gekoppelt ist
        if (savedInstanceState == null && vm.current != null) requestNotifications(onlyFirstTime = true)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        vm.handleIntent(intent)
        if (intent.action == Intent.ACTION_VIEW) requestNotifications(onlyFirstTime = true)
    }

    private fun requestNotifications() = requestNotifications(onlyFirstTime = false)

    private fun requestNotifications(onlyFirstTime: Boolean) {
        if (!Push.isConfigured) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            val prefs = getSharedPreferences("aic.ui", MODE_PRIVATE)
            val asked = prefs.getBoolean("askedNotifications", false)
            if (onlyFirstTime && asked) return
            prefs.edit().putBoolean("askedNotifications", true).apply()
            // Zweimal abgelehnt: Android fragt nicht mehr, dann bleiben nur die Systemeinstellungen
            if (asked && !shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)) {
                openNotificationSettings()
                return
            }
            notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
        } else if (!onlyFirstTime && !Push.notificationsEnabled(this)) {
            openNotificationSettings()
        }
    }

    private fun openNotificationSettings() {
        startActivity(
            Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, packageName),
        )
    }

    /** QR-Code über die Google Play-Dienste lesen – die App selbst braucht keine Kamera-Berechtigung. */
    private fun scanQr() {
        val options = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(this, options).startScan()
            .addOnSuccessListener { vm.offerPairLink(it.rawValue) }
            .addOnFailureListener { vm.toast("QR-Scanner nicht verfügbar. Bitte den Link einfügen.", true) }
    }
}
