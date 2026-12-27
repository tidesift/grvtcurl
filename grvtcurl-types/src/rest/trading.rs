//! Authenticated Trade Data order, Builder Fee, EIP-712 signature, and cancel models
//! (`https://trades.grvt.io/full/v1/*`), plus re-exports of account, transfer, and vault models.

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::rest::{
  account::{
    AggregatedAccountSummary, Fill, FillHistoryRequest, FundingAccountSummary, FundingPayment,
    FundingPaymentHistoryRequest, GetAllInitialLeverageRequest, InitialLeverageResult, Position,
    PositionsRequest, SetDeriskMmRatioRequest, SetInitialLeverageRequest,
    SetInitialLeverageResponse, SpotBalance, SubAccountHistoryRequest, SubAccountSummary,
    SubAccountSummaryRequest, VaultInvestment,
  },
  transfer::{
    DepositHistoryRequest, DepositRecord, TransferHistoryRequest, TransferRecord, TransferRequest,
    TransferResponse, WithdrawalHistoryRequest, WithdrawalRecord, WithdrawalRequest,
    WithdrawalResponse,
  },
  vault::{
    VaultBurnTokensRequest, VaultInvestRequest, VaultInvestorSummary, VaultInvestorSummaryRequest,
    VaultManagerInvestorHistoryItem, VaultManagerInvestorHistoryRequest, VaultRedeemCancelRequest,
    VaultRedeemRequest, VaultRedemptionQueueItem, VaultRequest, VaultViewRedemptionQueueRequest,
  },
};
use crate::{
  decimal::Decimal,
  enums::{Kind, OrderRejectReason, OrderStatus, TimeInForce, TriggerBy, TriggerType},
  error::{InvalidBuilderFeeError, InvalidSignatureRecoveryError},
  ids::{
    ClientOrderId, CurrencySymbol, Cursor, EvmAddress, HexBytes32, InstrumentName, NonZeroAddress,
    Nonce, OrderId, SubAccountId, TimestampMs, TimestampNs,
  },
};

/// Base-10 scaling exponent (`10^4` = centibeeps) used for `OrderWithBuilderFee.builderFee`.
pub const BUILDER_FEE_SCALE: i32 = 4;

/// Fixed-point scaling exponent (`10^9`) used for EIP-712 `OrderLeg.limitPrice`.
pub const PRICE_SCALE: i32 = 9;

/// Validated GRVT Builder Fee specification (`builder` + `fee`).
///
/// Pairing [`NonZeroAddress`] with a validated non-negative [`Decimal`] fee makes half-specified
/// or zero-address builder states unrepresentable: `Option<BuilderFeeSpec>` unambiguously selects
/// plain EIP-712 `Order` (`None`) vs. `OrderWithBuilderFee` (`Some`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct BuilderFeeSpec {
  /// Validated non-zero builder EVM address.
  builder: NonZeroAddress,
  /// Builder fee fraction (for example, `"0.001"` = 10 centibeeps = 0.1%).
  fee: Decimal,
}

impl BuilderFeeSpec {
  /// Validates and constructs a [`BuilderFeeSpec`].
  ///
  /// Rejects negative fees and values whose centibeep scaling (`floor(fee * 10^4)`) overflows
  /// `u32`.
  #[inline]
  pub fn try_new(builder: NonZeroAddress, fee: Decimal) -> Result<Self, InvalidBuilderFeeError> {
    if fee.is_negative() || fee.floor_scaled_u32(BUILDER_FEE_SCALE).is_none() {
      Err(InvalidBuilderFeeError::new(fee))
    } else {
      Ok(Self { builder, fee })
    }
  }

  /// Returns the EIP-712 `uint32 builderFee` value (`floor(fee * 10_000)` in centibeeps; e.g.,
  /// `"0.001"` -> `10`, `"0.00015"` -> `1`).
  #[inline]
  pub fn fee_centibeeps(&self) -> Option<u32> {
    self.fee.floor_scaled_u32(BUILDER_FEE_SCALE)
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{Deserializer, de::Error as DeError};

  #[derive(Deserialize)]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct BuilderFeeSpecWire {
    builder: NonZeroAddress,
    fee: Decimal,
  }

  impl<'de> Deserialize<'de> for BuilderFeeSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let wire = BuilderFeeSpecWire::deserialize(deserializer)?;
      Self::try_new(wire.builder, wire.fee).map_err(D::Error::custom)
    }
  }
};

/// Wire EIP-712 secp256k1 ECDSA signature object attached to `WalletLogin`, `Order`, `Transfer`,
/// `Withdrawal`, and `Vault` requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Signature {
  /// Checksummed `0x`-prefixed 20-byte signer EVM address.
  signer: EvmAddress,
  /// ECDSA `r` coordinate (`0x`-prefixed 64 hex digits).
  r: HexBytes32,
  /// ECDSA `s` coordinate (`0x`-prefixed 64 hex digits).
  s: HexBytes32,
  /// Ethereum ECDSA recovery identifier (`27` or `28`).
  v: u8,
  /// Signature expiration timestamp in Unix nanoseconds (quoted decimal string on wire).
  expiration: TimestampNs,
  /// Single-use EIP-712 `uint32` nonce.
  nonce: Nonce,
  /// Optional EIP-712 `chainId` echoed by some endpoints (accepts string `"325"` or integer `325`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  chain_id: Option<u64>,
}

impl Signature {
  /// Returns `Ok(())` if `v` is a canonical Ethereum ECDSA recovery byte (`27` or `28`).
  #[inline]
  pub const fn validate_recovery_id(&self) -> Result<(), InvalidSignatureRecoveryError> {
    match self.v {
      27 | 28 => Ok(()),
      other => Err(InvalidSignatureRecoveryError::new(other)),
    }
  }
}

/// Single leg inside a single-leg or multi-leg GRVT [`Order`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderLeg {
  /// Target instrument name (for example, `"BTC_USDT_Perp"`).
  instrument: InstrumentName,
  /// Contract size in base asset decimal units.
  size: Decimal,
  /// Limit price in quote decimal units (`"0"` for market orders).
  #[cfg_attr(feature = "serde", serde(default))]
  limit_price: Decimal,
  /// `true` when buying the base asset (`false` when selling).
  is_buying_asset: bool,
}

/// Take-profit / stop-loss parameters nested inside [`TriggerOrderMetadata`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TpslOrderMetadata {
  /// Benchmark price used to evaluate `trigger_price` (`LAST`, `MARK`, `INDEX`, `MID`).
  trigger_by: TriggerBy,
  /// Activation threshold price.
  trigger_price: Decimal,
  /// When `true`, closes the target position automatically upon trigger.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  close_position: bool,
  /// Whether this TP/SL order belongs to a split-position TP/SL configuration.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_split_position: Option<bool>,
}

/// Conditional trigger metadata nested inside [`OrderMetadata`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TriggerOrderMetadata {
  /// Trigger classification (`TAKE_PROFIT`, `STOP_LOSS`, or `UNSPECIFIED`).
  trigger_type: TriggerType,
  /// Take-profit / stop-loss activation configuration.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tpsl: Option<TpslOrderMetadata>,
}

/// Off-chain order metadata (unsigned; never transmitted to smart contracts).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderMetadata {
  /// Client-chosen active order identifier unique within the sub-account.
  client_order_id: ClientOrderId,
  /// Backend-populated receipt timestamp in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  create_time: Option<TimestampNs>,
  /// Optional trigger / TP-SL configuration.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger: Option<TriggerOrderMetadata>,
  /// Optional broker identifier.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  broker: Option<Utf8Bytes>,
  /// Maximum allowed slippage in basis points for an immediate-or-cancel order.
  #[view(default(value = None), skip(get, with))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  slippage_bps: Option<u32>,
  /// Whether the order is routed as an ECN quote.
  #[view(default(value = None), skip(get, with))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_ecn: Option<bool>,
  /// Request-for-quote identifier.
  #[view(default(value = None), skip(get, with))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  rfq_id: Option<Utf8Bytes>,
  /// Whether the quote is private.
  #[view(default(value = None), skip(get, with))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  is_private: Option<bool>,
}

/// Matching-engine runtime state of an [`Order`] (also delivered inside `v1.state` pushes).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderState {
  /// Current lifecycle status (`PENDING`, `OPEN`, `FILLED`, `REJECTED`, `CANCELLED`).
  status: OrderStatus,
  /// Rejection or cancellation reason, if applicable.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reject_reason: Option<OrderRejectReason>,
  /// Remaining resting sizes per leg (aligned with `Order.legs`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  book_size: ThinVec<Decimal>,
  /// Executed sizes per leg (aligned with `Order.legs`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  traded_size: ThinVec<Decimal>,
  /// Last state transition timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_time: Option<TimestampNs>,
  /// Volume-weighted average fill prices per leg (aligned with `Order.legs`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  avg_fill_price: ThinVec<Decimal>,
}

/// Complete GRVT order wire object used in `POST /full/v1/create_order`, `/full/v1/order`,
/// `/full/v1/open_orders`, `/full/v1/order_history`, and WebSocket `v1.order`.
///
/// Supports both plain EIP-712 `Order` and `OrderWithBuilderFee` payloads. Sentinel `builder`
/// values (`None`, `""`, `"0"`, `0x0000...0000`) are treated as "no builder" by
/// [`Order::has_builder`] and [`Order::builder_fee_spec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Order {
  /// Backend-assigned 128-bit order identifier (absent when submitting `create_order`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// `true` for a market order; `false` for a limit order.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  is_market: bool,
  /// Time-in-force policy (`GOOD_TILL_TIME`, `ALL_OR_NONE`, `IMMEDIATE_OR_CANCEL`,
  /// `FILL_OR_KILL`, `RETAIL_PRICE_IMPROVEMENT`).
  time_in_force: TimeInForce,
  /// Restrict order to resting maker liquidity only.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  post_only: bool,
  /// Restrict order to reducing an existing open position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Single-leg or multi-leg order specification.
  #[view(get(const = false))]
  legs: ThinVec<OrderLeg>,
  /// EIP-712 `Order` or `OrderWithBuilderFee` signature.
  signature: Signature,
  /// Off-chain order metadata (`client_order_id`, optional trigger / TP-SL).
  metadata: OrderMetadata,
  /// Matching-engine runtime state (populated on responses and `v1.order` pushes).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  state: Option<OrderState>,
  /// Optional Builder Fee recipient address (`None` or zero sentinel => plain `Order` EIP-712).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder: Option<EvmAddress>,
  /// Optional Builder Fee rate fraction (e.g., `"0.001"` -> `10` centibeeps).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_fee: Option<Decimal>,
}

impl Order {
  /// Attaches a validated [`BuilderFeeSpec`] atomically, populating both `builder` and
  /// `builder_fee`.
  #[inline]
  #[must_use]
  pub fn with_builder_fee_spec(mut self, spec: BuilderFeeSpec) -> Self {
    self.builder = Some(spec.builder.into_address());
    self.builder_fee = Some(spec.fee);
    self
  }

  /// Returns `true` if `builder` is present and not one of GRVT's zero/empty sentinels (`""`,
  /// `"0"`, `"0x0"`, or `0x0000...0000`).
  #[inline]
  pub fn has_builder(&self) -> bool {
    self
      .builder
      .as_ref()
      .is_some_and(|addr| !addr.is_zero_or_empty())
  }

  /// Extracts a validated [`BuilderFeeSpec`] when both a non-zero `builder` address and a valid
  /// `builder_fee` are present, returning `None` for sentinel/empty builder fields so callers
  /// unambiguously select plain EIP-712 `Order` vs. `OrderWithBuilderFee`.
  #[inline]
  pub fn builder_fee_spec(&self) -> Option<BuilderFeeSpec> {
    let raw_builder = self.builder.as_ref()?;
    if raw_builder.is_zero_or_empty() {
      return None;
    }
    let builder = NonZeroAddress::try_from_address(raw_builder.clone()).ok()?;
    let fee = self.builder_fee?;
    BuilderFeeSpec::try_new(builder, fee).ok()
  }
}

/// Request body for `POST /full/v1/create_order` and WS JSON-RPC `v1/create_order`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateOrderRequest {
  /// Signed order payload to submit.
  order: Order,
}

/// Request body for `POST /full/v1/cancel_order` and WS JSON-RPC `v1/cancel_order`.
///
/// Supply either `order_id` or `client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrderRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Backend-assigned order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Client-assigned order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Optional cancel request time-to-live in milliseconds (`0..=5000`; accepts string or int).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_u64_str_or_num"
    )
  )]
  time_to_live_ms: Option<u64>,
}

/// Request body for `POST /full/v1/cancel_all_orders` and WS JSON-RPC `v1/cancel_all_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelAllOrdersRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument kind filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Optional base currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Optional quote currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
}

/// Request body for `POST /full/v1/cancel_on_disconnect` (dead-man's switch) and WS JSON-RPC
/// `v1/cancel_on_disconnect`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOnDisconnectRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Countdown window in milliseconds (`Some(0)` disables cancel-on-disconnect; accepts string or
  /// integer on wire).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(
      default,
      skip_serializing_if = "Option::is_none",
      with = "crate::utils::serde::opt_timestamp_ms_str_or_num"
    )
  )]
  countdown_time: Option<TimestampMs>,
}

/// Request body for `POST /full/v1/order`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Backend-assigned order ID to look up.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Client-assigned order ID to look up.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Request body for `POST /full/v1/open_orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenOrdersRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument kind filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Optional base currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Optional quote currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
}

/// Request body for `POST /full/v1/order_history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderHistoryRequest {
  /// Target trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Optional instrument kind filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  kind: Option<ThinVec<Kind>>,
  /// Optional base currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base: Option<ThinVec<CurrencySymbol>>,
  /// Optional quote currency filter.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  quote: Option<ThinVec<CurrencySymbol>>,
  /// Inclusive lower bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  start_time: Option<TimestampNs>,
  /// Inclusive upper bound in Unix nanoseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  end_time: Option<TimestampNs>,
  /// Maximum number of orders per page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit: Option<u32>,
  /// Continuation cursor returned by a previous page.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cursor: Option<Cursor>,
}

/// Generic boolean acknowledgement payload (`{"ack": true}`) returned by cancel, risk, and vault
/// mutation endpoints.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AckResponse {
  /// Whether the server accepted the request.
  #[cfg_attr(
    feature = "serde",
    serde(deserialize_with = "crate::utils::serde::bool_or_string")
  )]
  ack: bool,
}

/// Order state update feed payload delivered on WebSocket `v1.state`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStateFeed {
  /// Backend-assigned order identifier.
  order_id: OrderId,
  /// Echoed client-assigned order identifier, if present.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Updated order state snapshot.
  order_state: OrderState,
}

/// Cancel TTL expiry notification payload delivered on WebSocket `v1.cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelStatusFeed {
  /// Trading sub-account identifier.
  sub_account_id: SubAccountId,
  /// Client-assigned order identifier, if supplied in the cancel request.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Backend-assigned order identifier, if supplied in the cancel request.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Associated rejection / cancellation reason.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<OrderRejectReason>,
  /// Update timestamp in Unix nanoseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  update_time: Option<TimestampNs>,
  /// Cancel status string (for example, `"EXPIRED"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancel_status: Option<Utf8Bytes>,
}
