window.pricing = Object.freeze({
  total(quantity) {
    if (!Number.isInteger(quantity) || quantity < 0 || quantity > 10000) {
      throw new Error('Enter a whole number between 0 and 10000.');
    }
    return quantity * 12.5;
  }
});
