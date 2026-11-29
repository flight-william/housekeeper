export function calculateInvoice(subtotal: number, rate: number) {
  const discount = subtotal * 0.1;
  const discounted = subtotal - discount;
  const tax = discounted * rate;
  const postage = discounted > 100 ? 0 : 8;
  const total = discounted + tax + postage;
  const cents = Math.round(total * 100);
  const payable = cents / 100;
  return { subtotal, discount, tax, postage, payable };
}
