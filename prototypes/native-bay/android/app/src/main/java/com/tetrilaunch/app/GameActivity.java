package com.tetrilaunch.app;

import android.app.AlertDialog;
import android.app.NativeActivity;
import android.os.Handler;
import android.os.Looper;

import com.revenuecat.purchases.CustomerInfo;
import com.revenuecat.purchases.Offering;
import com.revenuecat.purchases.Offerings;
import com.revenuecat.purchases.Package;
import com.revenuecat.purchases.ProductType;
import com.revenuecat.purchases.PurchaseParams;
import com.revenuecat.purchases.Purchases;
import com.revenuecat.purchases.PurchasesConfiguration;
import com.revenuecat.purchases.PurchasesError;
import com.revenuecat.purchases.interfaces.PurchaseCallback;
import com.revenuecat.purchases.interfaces.ReceiveCustomerInfoCallback;
import com.revenuecat.purchases.interfaces.ReceiveOfferingsCallback;
import com.revenuecat.purchases.models.StoreTransaction;

/** Android-only boundary for Play Billing. Menu, access and navigation live in Rust. */
public final class GameActivity extends NativeActivity {
    private static final int BUY = 1, RESTORE = 2, REFRESH = 3;
    private static final int IDLE = 0, TRIAL = 1, FULL = 2, BUSY = 3, UNAVAILABLE = 4,
            CANCELLED = 5, FAILED = 6, NOTHING_TO_RESTORE = 7;
    private final Handler main = new Handler(Looper.getMainLooper());
    private AlertDialog confirmation;
    private Purchases sdk;

    // A request owns its reply until Rust consumes it, including while Play has
    // focus. Keep passive SDK updates separate so a cache notification cannot
    // complete a pending purchase or replace a cancellation or restore error.
    private boolean inFlight;
    private volatile String quote = "";
    private volatile int quoteGeneration;

    // Rust can read a price while entitlement sync is running. Never use
    // the checkout reply slot for a passive offering lookup.
    public String storePrice(boolean refresh) {
        if (refresh) {
            int generation = ++quoteGeneration;
            quote = "";
            main.post(() -> {
                if (sdk == null || isFinishing() || isDestroyed()) return;
                try {
                    sdk.getOfferings(new ReceiveOfferingsCallback() {
                        @Override public void onReceived(Offerings offerings) {
                            Offering current = offerings.getCurrent();
                            Package item = current == null ? null : current.getLifetime();
                            if (item != null && item.getProduct().getType() == ProductType.INAPP
                                    && generation == quoteGeneration) {
                                quote = item.getProduct().getPrice().getFormatted();
                            }
                        }
                        @Override public void onError(PurchasesError error) {
                            // The native price confirmation can retry on demand.
                        }
                    });
                } catch (RuntimeException unavailable) {
                    // The fallback button can still request a fresh checkout.
                }
            });
        }
        return quote;
    }

    private int reply, latestAccess, reportedAccess;

    public synchronized int pollStore(int action) {
        if (action != IDLE && !inFlight) {
            if (BuildConfig.REVENUECAT_KEY.isEmpty()) return UNAVAILABLE;
            inFlight = main.post(() -> start(action));
            return inFlight ? BUSY : UNAVAILABLE;
        }
        if (inFlight) {
            if (reply == IDLE) return IDLE;
            int status = reply;
            reply = IDLE;
            inFlight = false;
            if (status == FULL || status == TRIAL) reportedAccess = status;
            if (status == NOTHING_TO_RESTORE) reportedAccess = TRIAL;
            return status;
        }
        if (latestAccess == reportedAccess) return IDLE;
        reportedAccess = latestAccess;
        return reportedAccess;
    }

    private synchronized int access(CustomerInfo info) {
        latestAccess = info.getEntitlements().getActive().containsKey("full_game") ? FULL : TRIAL;
        return latestAccess;
    }

    private synchronized void finishStore(int status) {
        reply = status;
    }

    private void start(int action) {
        if (isFinishing() || isDestroyed()) {
            finishStore(UNAVAILABLE);
            return;
        }
        try {
            if (sdk == null) {
                sdk = Purchases.isConfigured() ? Purchases.getSharedInstance()
                        : Purchases.configure(new PurchasesConfiguration.Builder(
                                getApplicationContext(), BuildConfig.REVENUECAT_KEY).build());
                sdk.setUpdatedCustomerInfoListener(this::access);
            }
            if (action == BUY) {
                sdk.getOfferings(new ReceiveOfferingsCallback() {
                    @Override public void onReceived(Offerings offerings) {
                        Offering current = offerings.getCurrent();
                        confirm(current == null ? null : current.getLifetime());
                    }
                    @Override public void onError(PurchasesError error) {
                        finishStore(UNAVAILABLE);
                    }
                });
                return;
            }
            ReceiveCustomerInfoCallback customer = new ReceiveCustomerInfoCallback() {
                @Override public void onReceived(CustomerInfo info) {
                    int status = access(info);
                    finishStore(action == RESTORE && status == TRIAL ? NOTHING_TO_RESTORE : status);
                }
                @Override public void onError(PurchasesError error) {
                    finishStore(action == REFRESH ? UNAVAILABLE : FAILED);
                }
            };
            if (action == RESTORE) sdk.restorePurchases(customer);
            else sdk.getCustomerInfo(customer);
        } catch (RuntimeException unavailable) {
            finishStore(UNAVAILABLE);
        }
    }

    private void confirm(Package lifetime) {
        if (lifetime == null || lifetime.getProduct().getType() != ProductType.INAPP
                || isFinishing() || isDestroyed() || !hasWindowFocus()) {
            finishStore(UNAVAILABLE);
            return;
        }
        String price = lifetime.getProduct().getPrice().getFormatted();
        if (price.trim().isEmpty()) {
            finishStore(UNAVAILABLE);
            return;
        }
        confirmation = new AlertDialog.Builder(this)
                .setTitle("Unlock the full game")
                .setMessage("All 10 tiers and 30 puzzles.\n\nOne-time purchase for " + price)
                .setPositiveButton("Continue to Google Play", (dialog, button) -> purchase(lifetime))
                .setNegativeButton(android.R.string.cancel, (dialog, button) -> finishStore(CANCELLED))
                .setOnCancelListener(dialog -> finishStore(CANCELLED))
                .setOnDismissListener(dialog -> confirmation = null)
                .show();
    }

    private void purchase(Package lifetime) {
        try {
            sdk.purchase(new PurchaseParams.Builder(this, lifetime).build(), new PurchaseCallback() {
                @Override public void onCompleted(StoreTransaction transaction, CustomerInfo info) {
                    // A transaction without the configured entitlement is a
                    // provisioning failure. Never infer access from payment.
                    finishStore(access(info) == FULL ? FULL : FAILED);
                }
                @Override public void onError(PurchasesError error, boolean cancelled) {
                    finishStore(cancelled ? CANCELLED : FAILED);
                }
            });
        } catch (RuntimeException unavailable) {
            finishStore(UNAVAILABLE);
        }
    }

    @Override protected void onDestroy() {
        if (confirmation != null) confirmation.dismiss();
        if (sdk != null) sdk.removeUpdatedCustomerInfoListener();
        super.onDestroy();
    }
}
